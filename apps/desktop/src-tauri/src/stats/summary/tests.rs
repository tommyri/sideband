use super::*;
use ss_client_core::stats::{
    EmojiCount, Entry, Person, Reactions, Share, Shared, TextCounts, TextRoom, TopMessage, Watch,
};

const MIN: i64 = 60_000;
const DAY: i64 = 24 * HOUR;
const SERVER: &str = "one.example:443";

/// Local time in October 2027, two hours ahead of UTC.
fn october(day: i64, hour: i64, minute: i64) -> i64 {
    let first = DateTime::parse_from_rfc3339("2027-10-01T00:00:00+02:00").unwrap();
    first.timestamp_millis() + (day - 1) * DAY + hour * HOUR + minute * MIN
}

fn id(number: u128) -> Id {
    Id::from_bytes(number.to_be_bytes())
}

const MINA: u128 = 1;
const OWEN: u128 = 2;
const ROOM: u128 = 10;

fn names() -> Names {
    Names {
        server: "Night Shift".into(),
        rooms: BTreeMap::from([(id(ROOM), "Green Room".into()), (id(11), "general".into())]),
        people: BTreeMap::from([(id(MINA), "Mina".into()), (id(OWEN), "Owen".into())]),
    }
}

fn span(start: i64, minutes: i64) -> Span {
    Span {
        id: Id::generate(),
        server: SERVER.into(),
        room: id(ROOM),
        start,
        end: start + minutes * MIN,
        offset: 120,
        length: u64::try_from(minutes * MIN).unwrap(),
    }
}

fn minutes(minutes: u64) -> u64 {
    minutes * 60_000
}

/// A stay with Mina for the first `friends` minutes' worth.
fn stay(start: i64, length: i64, friends: u64) -> Stay {
    let mina = Person {
        together: minutes(friends),
        ..Person::default()
    };
    Stay {
        span: span(start, length),
        continued: false,
        with_others: minutes(friends),
        talked: 0,
        turns: 0,
        longest_turn: 0,
        muted: 0,
        deafened: 0,
        most_people: if friends > 0 { 2 } else { 1 },
        first: false,
        last: false,
        people: if friends > 0 {
            BTreeMap::from([(id(MINA), mina)])
        } else {
            BTreeMap::new()
        },
    }
}

fn month(name: &str, records: impl IntoIterator<Item = Record>) -> (String, Month) {
    let mut month = Month::default();
    for record in records {
        month.save(Entry {
            profile: "primary".into(),
            names: names(),
            record,
        });
    }
    (name.into(), month)
}

fn stays(name: &str, stays: impl IntoIterator<Item = Stay>) -> (String, Month) {
    month(name, stays.into_iter().map(Record::Stay))
}

fn everything(months: impl IntoIterator<Item = (String, Month)>) -> Everything {
    Everything::new(months.into_iter().collect(), |_| 120)
}

fn summary(all: &Everything, period: &str) -> StatsSummary {
    let period = Period::parse(period).unwrap();
    all.summary(period, october(31, 12, 0), 120)
}

#[test]
fn periods_are_months_or_years() {
    for wrong in ["", "2027-13", "2027-00", "20x7", "2027-1-1", "-"] {
        assert_eq!(Period::parse(wrong), None, "{wrong}");
    }
    let year = Period::parse("2027").unwrap();
    assert!(year.has_month("2027-01") && !year.has_month("2026-12"));
    assert_eq!(year.before(), Period::parse("2026").unwrap());
    let january = Period::parse("2027-01").unwrap();
    assert_eq!(january.before(), Period::parse("2026-12").unwrap());
    assert_eq!(Period::parse("2028-02").unwrap().towers(), 29);
    let half = Period::parse("2027-H1").unwrap();
    assert!(half.has_month("2027-06") && !half.has_month("2027-07"));
    assert_eq!(half.towers(), 6);
    assert_eq!(half.end(), NaiveDate::from_ymd_opt(2027, 7, 1));
    assert_eq!(half.before(), Period::parse("2026-H1").unwrap());
}

#[test]
fn a_night_stays_in_one_piece() {
    // Saturday 16 October, 21:00 until 03:40.
    let all = everything([stays("2027-10", [stay(october(16, 21, 0), 400, 400)])]);
    let october = summary(&all, "2027-10");
    assert_eq!(october.towers.len(), 31);
    assert_eq!(october.towers[15].friends, minutes(400));
    assert_eq!((october.friends, october.days), (minutes(400), 1));
    let saturday = october.week[5];
    // 21:00 is the 16th hour from 06:00 and 03:00 the 22nd.
    assert_eq!(saturday[14], 0);
    assert_eq!(saturday[15..21], [minutes(60); 6]);
    assert_eq!(saturday[21], minutes(40));
    let night = october.night.unwrap();
    assert_eq!(night.amount, minutes(400));
    assert_eq!((night.day.as_str(), night.until), ("2027-10-16", Some(220)));
    let year = summary(&all, "2027");
    assert_eq!(year.towers.len(), 12);
    assert_eq!(year.towers[9].friends, minutes(400));
    assert!(year.current);
}

#[test]
fn new_years_eve_belongs_to_the_old_year() {
    let midnight = DateTime::parse_from_rfc3339("2028-01-01T00:00:00+02:00").unwrap();
    let midnight = midnight.timestamp_millis();
    // The recorder starts a new record in the new month.
    let mut after = stay(midnight, 120, 120);
    after.continued = true;
    let all = everything([
        stays("2027-12", [stay(midnight - 2 * HOUR, 120, 120)]),
        stays("2028-01", [after]),
    ]);
    assert_eq!(all.months(), ["2027-12"]);
    let december = summary(&all, "2027-12");
    assert_eq!(december.towers[30].friends, minutes(240));
    assert_eq!(december.people[0].together, minutes(240));
    assert_eq!(december.night.unwrap().amount, minutes(240));
    assert_eq!(summary(&all, "2028").friends, 0);
}

#[test]
fn two_computers_at_once_count_once() {
    // Both in the room from 20:00 to 21:00, and one of them alone before.
    let all = everything([
        stays("2027-10", [stay(october(5, 20, 0), 60, 60)]),
        stays(
            "2027-10",
            [
                stay(october(5, 19, 0), 60, 0),
                stay(october(5, 20, 0), 60, 60),
                stay(october(5, 20, 30), 60, 60),
            ],
        ),
    ]);
    let october = summary(&all, "2027-10");
    assert_eq!(october.friends, minutes(90));
    assert_eq!(october.alone, minutes(60));
    assert_eq!(october.people[0].together, minutes(90));
    assert_eq!(october.home.unwrap().time, minutes(90));
}

#[test]
fn time_alone_is_told_apart() {
    let all = everything([stays("2027-10", [stay(october(5, 20, 0), 60, 45)])]);
    let month = summary(&all, "2027-10");
    assert_eq!((month.friends, month.alone), (minutes(45), minutes(15)));
    // Only alone, so there is nothing to show.
    let all = everything([stays("2027-10", [stay(october(5, 20, 0), 60, 0)])]);
    assert_eq!(all.months(), [""; 0]);
}

#[test]
fn a_month_is_compared_with_a_whole_month_only() {
    let october_stay = || stays("2027-10", [stay(october(5, 20, 0), 60, 60)]);
    let mid_september = october(1, 20, 0) - 15 * DAY;
    let all = everything([
        october_stay(),
        stays("2027-09", [stay(mid_september, 30, 30)]),
    ]);
    assert_eq!(summary(&all, "2027-10").friends_before, None);
    let august = october(1, 20, 0) - 50 * DAY;
    let all = everything([
        october_stay(),
        stays("2027-09", [stay(mid_september, 30, 30)]),
        stays("2027-08", [stay(august, 30, 30)]),
    ]);
    assert_eq!(summary(&all, "2027-10").friends_before, Some(minutes(30)));
    assert_eq!(all.voice_from().unwrap(), "2027-08-12");
}

#[test]
fn moments_stand_out() {
    let mut early = stay(october(12, 20, 0), 60, 60);
    early.first = true;
    early.longest_turn = 252_000;
    early.talked = minutes(10);
    // Back after half an hour, on the same evening.
    let mut late = stay(october(12, 21, 30), 60, 60);
    late.last = true;
    late.most_people = 9;
    let alone = Stay {
        first: true,
        ..stay(october(20, 20, 0), 60, 0)
    };
    let all = everything([stays(
        "2027-10",
        [
            early,
            late,
            stay(october(13, 20, 0), 90, 90),
            stay(october(14, 20, 0), 90, 90),
            stay(october(16, 20, 0), 90, 90),
            alone,
        ],
    )]);
    let october = summary(&all, "2027-10");
    let night = october.night.unwrap();
    assert_eq!(night.amount, minutes(120));
    assert_eq!(
        (night.day.as_str(), night.until),
        ("2027-10-12", Some(1350))
    );
    let fullest = october.fullest.unwrap();
    assert_eq!(
        (fullest.amount, fullest.room),
        (9, Some("Green Room".into()))
    );
    let streak = october.streak.unwrap();
    assert_eq!((streak.amount, streak.day.as_str()), (3, "2027-10-12"));
    assert_eq!(streak.last_day.as_deref(), Some("2027-10-14"));
    assert_eq!(october.speech.unwrap().amount, 252_000);
    // Nobody came on the 20th.
    assert_eq!((october.first_in, october.last_out), (1, 1));
    let home = october.home.unwrap();
    assert_eq!(
        (home.name.as_str(), home.server.as_str()),
        ("Green Room", "Night Shift")
    );
    assert_eq!(home.time, minutes(390));
    assert_eq!(october.talked, minutes(10));
}

#[test]
fn shares_are_counted() {
    let watch = |start, person| {
        Record::Watch(Watch {
            span: span(start, 60),
            person: id(person),
        })
    };
    let all = everything([month(
        "2027-10",
        [
            Record::Share(Share {
                span: span(october(3, 20, 0), 30),
                source: Shared::Window,
                most_viewers: 6,
            }),
            // Two at once.
            watch(october(3, 20, 0), MINA),
            watch(october(3, 20, 0), OWEN),
            watch(october(4, 20, 0), OWEN),
        ],
    )]);
    let october = summary(&all, "2027-10");
    assert_eq!((october.shared, october.most_viewers), (minutes(30), 6));
    assert_eq!((october.watched, october.watched_days), (minutes(120), 2));
    let favourite = october.favourite.unwrap();
    assert_eq!(favourite.member.name, "Owen");
    assert_eq!(favourite.amount, minutes(120));
}

fn text(name: &str, read: i64, counts: TextCounts) -> (String, Month) {
    let from = DateTime::parse_from_rfc3339(&format!("{name}-01T00:00:00Z")).unwrap();
    let mut month = Month::default();
    let answer = TextMonth {
        from: from.timestamp_millis(),
        read,
        counts,
    };
    month.save_text(SERVER, answer, names());
    (name.into(), month)
}

fn messages(at: i64, sent: [u32; 6]) -> TextCounts {
    let general = TextRoom {
        kind: TextRoomKind::Channel,
        person: None,
        quarters: BTreeMap::from([(at / QUARTER_HOUR, sent)]),
    };
    TextCounts {
        rooms: BTreeMap::from([(id(11), general)]),
        ..TextCounts::default()
    }
}

#[test]
fn the_latest_answer_about_messages_holds() {
    let evening = october(2, 22, 15);
    let old = messages(evening, [3, 20, 1, 0, 0, 0]);
    let mut new = messages(evening, [5, 40, 2, 1, 3, 0]);
    let emoji = |count, name: Option<&str>| EmojiCount {
        count,
        name: name.map(Into::into),
    };
    new.given = Reactions {
        emoji: BTreeMap::from([
            ("🔥".into(), emoji(4, None)),
            ("custom:7".into(), emoji(9, Some("parrot"))),
        ]),
        people: BTreeMap::from([(id(OWEN), 13)]),
    };
    new.received.people = BTreeMap::from([(id(MINA), 7)]);
    new.replied_to = BTreeMap::from([(id(MINA), 2), (id(OWEN), 3)]);
    new.replied_by = BTreeMap::from([(id(MINA), 2)]);
    new.top = vec![TopMessage {
        room: id(11),
        id: id(99),
        reactions: 7,
    }];
    let all = everything([text("2027-10", 2, new), text("2027-10", 1, old)]);
    assert_eq!(all.months(), ["2027-10"]);
    let october = summary(&all, "2027-10");
    assert_eq!(
        (october.messages, october.words, october.replies),
        (5, 40, 2)
    );
    assert_eq!((october.files, october.links, october.gifs), (1, 3, 0));
    assert_eq!((october.message_days, october.towers[1].messages), (1, 5));
    // Saturday at 22:00, in messages: there was no time in voice.
    assert_eq!(october.week[5][16], 5);
    assert_eq!(october.emoji[0].text, "parrot");
    assert_eq!(october.emoji[0].server.as_deref(), Some(SERVER));
    assert_eq!(october.emoji[1].server, None);
    assert_eq!(october.fan.unwrap().member.name, "Mina");
    assert_eq!(october.cheered.unwrap().amount, 13);
    let buddy = october.reply_buddy.unwrap();
    assert_eq!((buddy.member.name.as_str(), buddy.amount), ("Mina", 4));
    let loved = &october.loved[0];
    assert_eq!((loved.name.as_str(), loved.reactions), ("general", 7));
    assert!(!loved.direct);
    assert_eq!(all.text_from(|_| 120), None);
    assert_eq!(all.voice_from(), None);
}

#[test]
fn messages_follow_local_days_across_months() {
    // 1 October, 01:00 local time: still 30 September here and in UTC.
    let all = everything([text(
        "2027-09",
        1,
        messages(october(1, 1, 0), [4, 0, 0, 0, 0, 0]),
    )]);
    assert_eq!(all.months(), ["2027-09"]);
    // 1 October, 07:00 where the member is 8 hours ahead of UTC.
    let at = october(1, 1, 0);
    let all = Everything::new(
        vec![text("2027-09", 1, messages(at, [4, 0, 0, 0, 0, 0]))],
        |_| 480,
    );
    assert_eq!(all.months(), ["2027-10"]);
    assert_eq!(summary(&all, "2027-10").towers[0].messages, 4);
}

#[test]
fn deleted_stats_say_from_when_messages_count() {
    let (name, mut month) = text("2027-10", 1, messages(october(9, 12, 0), [1; 6]));
    month.text.get_mut(SERVER).unwrap().from = october(8, 0, 30);
    let all = everything([(name, month)]);
    assert_eq!(all.text_from(|_| 120).unwrap(), "2027-10-08");
}

#[test]
fn a_damaged_month_is_missed_where_it_belongs() {
    let damaged = BTreeSet::from(["2027-09".to_owned()]);
    let months = ["2027-09".to_owned(), "2027-10".to_owned()];
    let missed = |months: &[String], period| missed(&damaged, months, Period::parse(period));
    assert!(missed(&months, "2027-09") && missed(&months, "2027"));
    assert!(!missed(&months, "2027-10"));
    // The member cannot go there.
    assert!(missed(&months[1..], "2027-10"));
    assert!(super::missed(&damaged, &[], None));
}

/// Local time in the first half of 2027.
fn at(month: u32, day: u32, hour: i64, minute: i64) -> i64 {
    let day = NaiveDate::from_ymd_opt(2027, month, day).unwrap();
    let midnight = day.and_hms_opt(0, 0, 0).unwrap().and_utc();
    midnight.timestamp_millis() + (hour - 2) * HOUR + minute * MIN
}

fn review(all: &Everything) -> review::StatsReview {
    let period = Period::parse("2027-H1").unwrap();
    all.review(period, at(7, 1, 6, 0), 120).unwrap()
}

/// What the frontend gets.
fn json(review: &review::StatsReview) -> serde_json::Value {
    serde_json::to_value(review).unwrap()
}

#[test]
fn a_review_opens_when_its_time_has_come() {
    let open = |period, now| review::is_open(Period::parse(period).unwrap(), now, 120);
    let offered = |now| review::offered(now, 120).map(|period| period.to_string());
    assert!(!open("2027-H1", at(7, 1, 5, 59)));
    assert_eq!(offered(at(7, 1, 5, 59)), None);
    assert!(open("2027-H1", at(7, 1, 6, 0)));
    assert_eq!(offered(at(7, 1, 6, 0)).unwrap(), "2027-H1");
    assert_eq!(offered(at(8, 1, 5, 59)).unwrap(), "2027-H1");
    assert_eq!(offered(at(8, 1, 6, 0)), None);
    // The year does not wait for its last day, and stays until February.
    assert!(!open("2027", at(12, 15, 5, 59)));
    assert_eq!(offered(at(12, 15, 5, 59)), None);
    assert!(open("2027", at(12, 15, 6, 0)) && open("2027-H1", at(12, 15, 6, 0)));
    assert_eq!(offered(at(12, 15, 6, 0)).unwrap(), "2027");
    let year = 365 * DAY;
    assert_eq!(offered(at(2, 1, 5, 59) + year).unwrap(), "2027");
    assert_eq!(offered(at(2, 1, 6, 0) + year), None);
    assert!(open("2027", at(2, 1, 6, 0) + year));
    // The next year has a review too, but no half-year review.
    assert_eq!(offered(at(12, 20, 12, 0) + year + DAY).unwrap(), "2028");
    assert!(!open("2028-H1", at(12, 20, 12, 0) + year));
    // Only some of 2026 was recorded.
    assert!(!open("2026", at(7, 1, 6, 0)) && !open("2027-10", at(12, 20, 12, 0)));
    assert_eq!(offered(at(1, 5, 12, 0)), None);
}

#[test]
fn the_longest_night_says_who_was_there() {
    let mut early = stay(at(3, 13, 20, 15), 60, 60);
    for (person, minutes_) in [(OWEN, 30), (3, 20), (4, 10), (5, 5)] {
        let person_ = Person {
            together: minutes(minutes_),
            ..Person::default()
        };
        early.people.insert(id(person), person_);
    }
    let all = everything([stays("2027-03", [early, stay(at(3, 13, 21, 45), 395, 395)])]);
    let review = json(&review(&all));
    let night = &review["night"];
    // 20:15 until 04:20.
    assert_eq!(
        (&night["from"], &night["until"]),
        (&1215.into(), &260.into())
    );
    let names: Vec<_> = night["people"].as_array().unwrap().iter().collect();
    assert_eq!(names.len(), 3);
    assert_eq!(
        (&names[0]["name"], &names[1]["name"]),
        (&"Mina".into(), &"Owen".into())
    );
    assert_eq!(night["others"], 2);
}

#[test]
fn a_new_member_gets_their_own_months() {
    let all = everything([stays("2027-05", [stay(at(5, 8, 20, 0), 60, 60)])]);
    let new = json(&review(&all));
    assert_eq!(
        (&new["firstMonth"], &new["lastMonth"]),
        (&"2027-05".into(), &"2027-06".into())
    );
    assert_eq!(new["voiceFrom"], "2027-05-08");
    assert_eq!(new["summary"]["towers"].as_array().unwrap().len(), 6);
    assert_eq!(new["summary"]["towers"][4]["friends"], 3_600_000);
    // They were there last year too, only not in voice.
    let december = DateTime::parse_from_rfc3339("2026-12-05T20:00:00Z").unwrap();
    let all = everything([
        stays("2027-05", [stay(at(5, 8, 20, 0), 60, 60)]),
        text(
            "2026-12",
            1,
            messages(december.timestamp_millis(), [4, 9, 0, 0, 0, 0]),
        ),
    ]);
    assert_eq!(json(&review(&all))["firstMonth"], "2027-01");
    // Nothing in the half.
    let all = everything([stays("2027-10", [stay(october(5, 20, 0), 60, 60)])]);
    let period = Period::parse("2027-H1").unwrap();
    assert_eq!(all.review(period, at(7, 1, 6, 0), 120), None);
}

fn kinds(all: &Everything) -> Vec<String> {
    let traits = json(&review(all))["traits"].clone();
    let traits = traits.as_array().unwrap().iter();
    traits.map(|t| t["kind"].as_str().unwrap().into()).collect()
}

#[test]
fn a_member_is_what_stands_out_the_most() {
    let evenings = |change: &dyn Fn(u32, &mut Stay)| {
        let stays_ = (1..=20).map(|day| {
            let mut stay = stay(at(3, day, 20, 0), 120, 120);
            change(day, &mut stay);
            stay
        });
        everything([
            stays("2027-01", [stay(at(1, 2, 20, 0), 60, 60)]),
            stays("2027-03", stays_),
        ])
    };
    assert_eq!(kinds(&evenings(&|_, _| {})), [""; 0]);
    let last = |every| evenings(&move |day, stay: &mut Stay| stay.last = day % every == 0);
    assert_eq!(kinds(&last(2)), ["lastOut"]);
    assert_eq!(kinds(&last(7)), [""; 0]);
    let night = |hours: i64| {
        evenings(&move |day, stay: &mut Stay| {
            stay.last = day % 3 == 0;
            stay.span.start += hours * HOUR;
            stay.span.end += hours * HOUR;
        })
    };
    // From 23:00 to 01:00, and at most a third of the lights.
    assert_eq!(kinds(&night(3)), ["nightOwl"]);
    assert_eq!(
        json(&review(&night(3)))["traits"][0]["amount"],
        minutes(20 * 60)
    );
    let talk = |talked, heard| {
        evenings(&move |_, stay: &mut Stay| {
            stay.talked = minutes(talked);
            stay.people.get_mut(&id(MINA)).unwrap().heard = minutes(heard);
        })
    };
    assert_eq!(kinds(&talk(30, 5)), ["storyteller"]);
    assert_eq!(kinds(&talk(5, 30)), ["listener"]);
    assert_eq!(kinds(&talk(20, 20)), [""; 0]);
}

#[test]
fn someone_who_only_writes_is_a_wordsmith() {
    let some = |count| {
        text(
            "2027-02",
            1,
            messages(at(2, 5, 20, 0), [count, 9, 0, 0, 0, 0]),
        )
    };
    assert_eq!(kinds(&everything([some(600)])), ["wordsmith"]);
    assert_eq!(kinds(&everything([some(400)])), [""; 0]);
}

#[test]
fn a_year_is_told_by_month_and_day() {
    let with = |person: u128, start, length: i64| {
        let mut stay = stay(start, length, length.unsigned_abs());
        let mina = stay.people.remove(&id(MINA)).unwrap();
        stay.people.insert(id(person), mina);
        stay
    };
    let mut talk = with(MINA, at(1, 5, 20, 0), 120);
    talk.talked = minutes(40);
    talk.people.get_mut(&id(MINA)).unwrap().heard = minutes(70);
    let mut other = with(OWEN, at(3, 13, 20, 0), 60);
    other.span.room = id(11);
    let all = everything([
        stays("2027-01", [talk]),
        // Until 05:30 the next morning, which is still 13 March.
        stays(
            "2027-03",
            [
                with(MINA, at(3, 13, 21, 0), 510),
                other,
                with(OWEN, at(3, 20, 20, 0), 600),
            ],
        ),
    ]);
    let year = Period::parse("2027").unwrap();
    let told = |now| json(&all.review(year, now, 120).unwrap());
    let review = told(at(12, 15, 6, 0));
    assert_eq!(
        (&review["period"], &review["summary"]["current"]),
        (&"2027".into(), &true.into())
    );
    assert_eq!(told(at(12, 31, 6, 0) + DAY)["summary"]["current"], false);
    let year = &review["year"];
    assert_eq!(year["people"][0]["name"], "Mina");
    assert_eq!(year["people"][1], serde_json::Value::Null);
    assert_eq!(year["people"][2]["name"], "Owen");
    let days = year["days"].as_array().unwrap();
    assert_eq!((days.len(), &days[4]), (365, &minutes(120).into()));
    assert_eq!(days[31 + 28 + 12], minutes(570));
    assert_eq!(days[31 + 28 + 13], 0);
    let rooms: Vec<_> = year["rooms"].as_array().unwrap().iter().collect();
    assert_eq!(rooms.len(), 2);
    assert_eq!(
        (&rooms[0]["name"], &rooms[1]["name"]),
        (&"Green Room".into(), &"general".into())
    );
    assert_eq!(
        (&year["talk"][0]["own"], &year["talk"][0]["heard"]),
        (&minutes(40).into(), &minutes(70).into())
    );
    assert_eq!(year["talk"].as_array().unwrap().len(), 12);
    // 21:00 and 510 minutes is 05:30, before the night that ended at 06:00.
    assert_eq!(year["latest"], 6 * 60);
    // The half-year review has none of this.
    let half = Period::parse("2027-H1").unwrap();
    let half = all.review(half, at(12, 15, 6, 0), 120).unwrap();
    assert_eq!(json(&half)["year"], serde_json::Value::Null);
}
