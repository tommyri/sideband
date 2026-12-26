use super::*;
use crate::test_support::World;
use ss_client_core::{
    stats::{Record, VoiceSample},
    voice::SpeechTotals,
};

/// 15 January 2027, 12:00 UTC.
const NOON: i64 = 1_800_014_400_000;

struct Computer {
    dir: tempfile::TempDir,
    stats: Stats,
    sample: Sample,
}

impl Computer {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("profile.json"),
            r#"{"name":"Sam","key_id":"local-item"}"#,
        )
        .unwrap();
        Self {
            stats: {
                let stats = Stats::new(dir.path().join("profile.json"));
                stats.notice("primary", false).unwrap();
                stats
            },
            dir,
            sample: Sample {
                now: NOON,
                ..Sample::default()
            },
        }
    }

    fn month(&self) -> PathBuf {
        self.dir.path().join("stats/2027-01.json")
    }

    fn records(&self) -> Vec<Record> {
        let month = Month::parse(&fs::read(self.month()).unwrap()).unwrap();
        month.records.into_values().collect()
    }

    fn join(&mut self) {
        self.sample.voice = Some(VoiceSample {
            session: Id::generate().to_string(),
            profile: "primary".into(),
            server: "one.example:443".into(),
            room: Id::generate(),
            names: Names::default(),
            seated: true,
            muted: false,
            deafened: false,
            others: BTreeSet::new(),
            speech: SpeechTotals::default(),
        });
    }

    /// Returns whether every save went well.
    fn pass(&mut self, seconds: u32) -> bool {
        let mut saved = true;
        for _ in 0..seconds {
            self.sample.clock += SAMPLE_EVERY;
            self.sample.now += 1000;
            saved &= self.stats.sample(self.sample.clone());
        }
        saved
    }
}

#[test]
fn a_running_stay_is_saved_every_minute_and_finished_on_quit() {
    let mut computer = Computer::new();
    computer.join();
    computer.pass(30);
    assert!(!computer.month().exists());
    computer.pass(60);
    let [running] = &computer.records()[..] else {
        panic!("one record");
    };
    // What a crash here would leave behind.
    let length = running.span().length;
    assert!((30_000..=90_000).contains(&length), "{length}");
    computer.stats.close();
    let [finished] = &computer.records()[..] else {
        panic!("the finished record replaces the running one");
    };
    assert_eq!(finished.span().id, running.span().id);
    assert_eq!(finished.span().length, 89_000);
    // Leaving servers can still be going on.
    computer.pass(120);
    assert_eq!(computer.records().len(), 1);
}

#[test]
fn turning_recording_off_keeps_the_past_and_records_nothing_more() {
    let mut computer = Computer::new();
    assert!(computer.stats.settings("primary").unwrap().recording);
    computer.join();
    computer.pass(11);
    computer.stats.set_recording("primary", false).unwrap();
    computer.pass(120);
    assert_eq!(computer.records().len(), 1);
    assert_eq!(computer.records()[0].span().length, 10_000);

    // The choice outlives the app.
    let reopened = Stats::new(computer.dir.path().join("profile.json"));
    assert!(!reopened.settings("primary").unwrap().recording);

    computer.stats.set_recording("primary", true).unwrap();
    computer.pass(120);
    let records = computer.records();
    assert_eq!(records.len(), 2);
    assert!(matches!(&records[1], Record::Stay(stay) if stay.continued && !stay.first));
}

#[test]
fn nothing_is_recorded_before_the_notice_is_on_screen() {
    let mut computer = Computer::new();
    fs::remove_dir_all(computer.dir.path().join("stats")).unwrap();
    computer.stats = Stats::new(computer.dir.path().join("profile.json"));
    let settings = |computer: &Computer| computer.stats.settings("primary").unwrap();
    let new = StatsSettings {
        recording: true,
        notice: true,
        empty: true,
        synced: false,
    };
    computer.join();
    computer.pass(90);
    assert_eq!(settings(&computer), new);
    assert!(!computer.dir.path().join("stats").exists());

    computer.stats.notice("primary", false).unwrap();
    computer.pass(1);
    // It counts from here, and the notice stays until it is answered.
    assert_eq!(settings(&computer), new);
    computer.pass(5);
    assert_eq!(
        settings(&computer),
        StatsSettings {
            empty: false,
            ..new
        }
    );
    let reopened = Stats::new(computer.dir.path().join("profile.json"));
    assert!(reopened.settings("primary").unwrap().notice);

    computer.stats.notice("primary", true).unwrap();
    // A late report that it is on screen does not bring it back.
    computer.stats.notice("primary", false).unwrap();
    assert!(!settings(&computer).notice);
    computer.stats.close();
    assert_eq!(computer.records()[0].span().length, 5_000);
}

#[test]
fn using_the_switch_answers_the_notice() {
    let computer = Computer::new();
    for recording in [false, true] {
        computer.stats.set_recording("primary", recording).unwrap();
        let settings = computer.stats.settings("primary").unwrap();
        assert_eq!((settings.recording, settings.notice), (recording, false));
    }
}

#[test]
fn a_notice_that_did_not_mention_messages_comes_back_once() {
    let mut computer = Computer::new();
    let file = computer.dir.path().join("stats/settings.json");
    let reads = || Settings::read(&computer.dir.path().join("profile.json"));
    // Saved by a Sideband that only recorded voice.
    fs::write(
        &file,
        r#"{"recording":true,"notice":"answered","cleared":0}"#,
    )
    .unwrap();
    assert!(computer.stats.settings("primary").unwrap().notice);
    assert!(reads().records() && !reads().counts_text());
    computer.stats.notice("primary", false).unwrap();
    assert!(reads().counts_text());
    assert!(computer.stats.settings("primary").unwrap().notice);
    computer.stats.notice("primary", true).unwrap();
    assert!(!computer.stats.settings("primary").unwrap().notice);

    // Someone who had turned recording off is left alone.
    let off = r#"{"recording":false,"notice":"answered","cleared":0}"#;
    fs::write(&file, off).unwrap();
    assert!(!computer.stats.settings("primary").unwrap().notice);
    assert!(!reads().counts_text());
    computer.stats = Stats::new(computer.dir.path().join("profile.json"));
    computer.join();
    computer.pass(120);
    assert!(!computer.month().exists());
}

#[test]
fn a_server_is_looked_at_every_ten_minutes_and_right_after_a_choice() {
    let computer = Computer::new();
    let start = Instant::now();
    let due = |server, minutes: u64| {
        let now = start + Duration::from_secs(minutes * 60);
        computer.stats.text_check_due("primary", server, now)
    };
    assert!(due("one", 0) && due("two", 5));
    assert!(!due("one", 9) && due("one", 10) && !due("two", 14));
    computer.stats.set_recording("primary", true).unwrap();
    assert!(due("one", 14) && due("two", 14));
    let notes = [true, true, false, true]
        .map(|failed| computer.stats.text_checked("primary", "one", failed));
    assert_eq!(notes, [true, false, false, true]);
}

#[test]
fn asking_a_server_that_had_nothing_leaves_stats_empty() {
    let computer = Computer::new();
    let path = computer.dir.path().join("profile.json");
    let text = |counts| ss_client_core::stats::TextMonth {
        from: 0,
        read: NOON,
        counts,
    };
    let save = |counts| {
        edit(&path, "2027-01", |month| {
            month.save_text("one.example:443", text(counts), Names::default());
        })
        .unwrap();
        computer.stats.settings("primary").unwrap().empty
    };
    let some = ss_client_core::stats::TextCounts {
        replied_by: [(Id::nil(), 1)].into(),
        ..Default::default()
    };
    assert!(save(ss_client_core::stats::TextCounts::default()));
    assert!(!save(some));
}

#[test]
fn unreadable_settings_do_not_record() {
    let mut computer = Computer::new();
    computer.stats.set_recording("primary", false).unwrap();
    fs::write(computer.dir.path().join("stats/settings.json"), "{").unwrap();
    computer.join();
    computer.pass(120);
    assert!(!computer.month().exists());
}

#[test]
fn deleting_removes_the_past_and_the_present_but_not_the_choice() {
    let mut computer = Computer::new();
    computer.stats.delete("primary").unwrap();
    computer.stats.set_recording("primary", true).unwrap();
    computer.join();
    computer.pass(90);
    fs::write(computer.dir.path().join("stats/2026-12.damaged.json"), "").unwrap();
    computer.stats.delete("primary").unwrap();
    let left: Vec<_> = fs::read_dir(computer.dir.path().join("stats"))
        .unwrap()
        .map(|file| file.unwrap().file_name())
        .collect();
    assert_eq!(left, [SETTINGS]);
    computer.pass(11);
    computer.stats.close();
    assert_eq!(computer.records()[0].span().length, 10_000);
}

#[test]
fn a_removed_profile_does_not_get_its_folder_back() {
    let mut computer = Computer::new();
    computer.join();
    computer.pass(90);
    let profile = computer.dir.path().join("profile.json");
    fs::remove_file(&profile).unwrap();
    computer.stats.forget("primary", &profile).unwrap();
    computer.pass(120);
    computer.stats.close();
    assert!(!computer.dir.path().join("stats").exists());
}

#[test]
fn a_damaged_month_is_set_aside_and_a_newer_one_is_left_alone() {
    let mut computer = Computer::new();
    fs::write(computer.month(), "damaged").unwrap();
    computer.join();
    assert!(computer.pass(90));
    assert_eq!(computer.records().len(), 1);
    assert_eq!(
        fs::read(computer.dir.path().join("stats/2027-01.damaged.json")).unwrap(),
        b"damaged"
    );

    let newer = br#"{"version":99}"#;
    fs::write(computer.month(), newer).unwrap();
    assert!(!computer.pass(60), "the first failure is reported");
    assert!(computer.pass(60), "and the next ones are not");
    assert_eq!(fs::read(computer.month()).unwrap(), newer);
    // The ended stay waits until it can be saved.
    computer.sample.voice = None;
    computer.pass(1);
    fs::remove_file(computer.month()).unwrap();
    computer.pass(60);
    assert_eq!(computer.records().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_real_voice_room_is_sampled_with_its_names() {
    let dir = tempfile::tempdir().unwrap();
    let state = AppState::open(dir.path()).unwrap();
    let world = World::join(&state).await;
    world.join_voice(&state).await;
    let (sharing, viewers) = (Sharing::default(), Viewers::default());
    // Without a local profile there is nowhere to keep stats.
    assert!(collect(&state, &sharing, &viewers).await.voice.is_none());

    state.clients().set_profile(&world.key, "primary");
    let sample = collect(&state, &sharing, &viewers).await;
    let voice = sample.voice.unwrap();
    assert_eq!(voice.room, world.voice);
    assert_eq!(voice.server, world.key.as_str());
    assert!(voice.seated && voice.others.is_empty());
    let room = world.store.read().channels[&world.voice].name.clone();
    assert_eq!(voice.names.rooms[&world.voice], room);
    assert_ne!(voice.names.server, "");

    let guest_dir = tempfile::tempdir().unwrap();
    let guest = AppState::open(guest_dir.path()).unwrap();
    let owner = state.clients().session(&world.key).unwrap().client.clone();
    world.join_as_guest(&owner, &guest).await;
    crate::voice::join_with_config(
        &guest,
        world.key.as_str().into(),
        world.voice.to_string(),
        ss_client_core::AudioConfig {
            source: ss_client_core::AudioSource::Test,
            ..Default::default()
        },
        None,
    )
    .await
    .unwrap();
    let voice = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let voice = collect(&state, &sharing, &viewers).await.voice.unwrap();
            if !voice.others.is_empty() {
                break voice;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(voice.others.len(), 1);
    let person = voice.others.first().unwrap();
    assert_eq!(voice.names.people[person], "guest");

    crate::voice::stop(&guest, None).await;
    crate::voice::stop(&state, None).await;
    assert!(collect(&state, &sharing, &viewers).await.voice.is_none());
}

#[test]
fn a_page_has_every_computer_and_says_what_is_missing() {
    let mut computer = Computer::new();
    let page = |computer: &Computer, period| {
        computer
            .stats
            .page("primary", period, computer.sample.now, |_| 0)
            .unwrap()
    };
    let empty = page(&computer, None);
    assert!(empty.recording && !empty.missed);
    assert_eq!((empty.months.len(), empty.summary), (0, None));
    computer.join();
    let voice = computer.sample.voice.as_mut().unwrap();
    voice.others.insert(Id::generate());
    computer.pass(120);
    computer.stats.close();
    let january = page(&computer, None);
    assert_eq!(january.months, ["2027-01"]);
    assert_eq!(january.period.as_deref(), Some("2027-01"));
    // Another computer was there in December.
    let other = computer
        .dir
        .path()
        .join("stats/computers")
        .join("a".repeat(64));
    fs::create_dir_all(&other).unwrap();
    let mut month = Month::parse(&fs::read(computer.month()).unwrap()).unwrap();
    for record in month.records.values_mut() {
        let Record::Stay(stay) = record else { panic!() };
        stay.span.start -= 31 * 86_400_000;
        stay.span.end -= 31 * 86_400_000;
        stay.span.id = Id::generate();
    }
    fs::write(other.join("2026-12.json"), month.to_bytes().unwrap()).unwrap();
    let both = page(&computer, Some("2026-12"));
    assert_eq!(both.months, ["2026-12", "2027-01"]);
    assert_eq!(both.period.as_deref(), Some("2026-12"));
    // There is nothing in 2025, so this is the latest month.
    assert_eq!(page(&computer, Some("2025")).period, january.period);
    fs::write(other.join("2026-12.json"), "{").unwrap();
    fs::write(computer.dir.path().join("stats/2026-11.damaged.json"), "{").unwrap();
    let missed = page(&computer, Some("2027"));
    assert!(missed.missed);
    assert_eq!(missed.months, ["2027-01"]);
}

#[test]
fn a_review_is_offered_until_it_was_seen() {
    let mut computer = Computer::new();
    computer.join();
    let voice = computer.sample.voice.as_mut().unwrap();
    voice.others.insert(Id::generate());
    computer.pass(120);
    computer.stats.close();
    let review = |computer: &Computer, month, period| {
        let day = chrono::NaiveDate::from_ymd_opt(2027, month, 16).unwrap();
        let noon = day.and_hms_opt(12, 0, 0).unwrap().and_utc();
        let now = noon.timestamp_millis();
        let stats = &computer.stats;
        stats.review("primary", period, now, |_| 0).unwrap()
    };
    let half = Some("2027-H1");
    assert_eq!(review(&computer, 6, half), None);
    assert!(!review(&computer, 7, None).unwrap().missed);
    assert_eq!(review(&computer, 8, None), None);
    computer.stats.review_seen("primary", "2027-H1").unwrap();
    assert_eq!(review(&computer, 7, None), None);
    assert!(computer.stats.settings("primary").unwrap().recording);
    // It stays in Your stats.
    assert!(review(&computer, 8, half).is_some());
    // The year is another one.
    assert_eq!(review(&computer, 11, Some("2027")), None);
    assert!(review(&computer, 12, None).is_some());
    computer.stats.review_seen("primary", "2027").unwrap();
    assert_eq!(review(&computer, 12, None), None);
    assert!(review(&computer, 12, Some("2027")).is_some());
    assert!(computer.stats.review_seen("primary", "June").is_err());
    fs::write(computer.dir.path().join("stats/2027-02.json"), "{").unwrap();
    assert!(review(&computer, 7, half).unwrap().missed);
}
