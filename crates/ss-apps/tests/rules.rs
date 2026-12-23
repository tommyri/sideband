#![allow(clippy::all, clippy::pedantic, missing_docs)]
use serde_json::{Value, json};
use ss_apps::{App, Env, Manifest, Member};

const NOON: i64 = 1_798_027_200_000; // 2026-12-23 12:00 UTC
fn members() -> Vec<Member> {
    ["mina", "owen", "noah"].map(|n| Member { id: n.into(), name: n.into(), manager: n == "mina" }).to_vec()
}
fn at(now: i64, members: &[Member]) -> Env<'_> { Env { now, zone: 0, members } }
fn app(data: Value, more: Value) -> App {
    let mut m = json!({ "project": "t", "name": "Test", "data": data });
    for (k, v) in more.as_object().unwrap() { m[k] = v.clone() }
    let m: Manifest = serde_json::from_value(m).unwrap();
    App::new(m, &at(NOON, &members()))
}
fn dives() -> Value {
    json!({ "dives": { "kind": "list", "shape": { "depth": { "t": "number", "a": { "min": 0, "max": 700 } }, "note": { "t": "text" } },
        "rules": { "perMember": 1, "shows": "count", "see": { "owner": true, "everyone": { "w": "any", "a": [{ "w": "submitted", "a": ["dives"] }, { "w": "roundEnds" }] } } } } })
}
fn daily() -> Value { json!({ "round": { "every": "day", "name": "Dive {n}", "number": 160, "on": "2026-12-22" } }) }
fn add(key: &str, item: Value) -> Vec<Value> { vec![json!({ "op": "add", "key": key, "item": item })] }

#[test]
fn a_seal_holds_for_everyone_and_the_bytes_do_not_depend_on_the_secret() {
    let (m, mut a, mut b) = (members(), app(dives(), daily()), app(dives(), daily()));
    let env = at(NOON, &m);
    a.change(&env, "owen", None, &add("dives", json!({ "depth": 7, "note": "secret-a" }))).unwrap();
    b.change(&env, "owen", None, &add("dives", json!({ "depth": 650, "note": "a much longer secret" }))).unwrap();
    // Mina is a manager and still sees nothing but the count.
    for viewer in ["mina", "noah"] {
        assert_eq!(a.view(&env, viewer, None).to_string(), b.view(&env, viewer, None).to_string());
        assert_eq!(a.view(&env, viewer, None)["data"]["dives"]["count"], 1);
        assert_eq!(a.sealed(&env, viewer).len(), 1);
    }
    assert_eq!(a.view(&env, "owen", None)["data"]["dives"]["mine"][0]["depth"], 7);
    // It opens for the one who submits, and for nobody else.
    a.change(&env, "noah", None, &add("dives", json!({ "depth": 1, "note": "" }))).unwrap();
    assert_eq!(a.view(&env, "noah", None)["data"]["dives"]["all"].as_array().unwrap().len(), 2);
    assert_eq!(a.view(&env, "mina", None)["data"]["dives"]["all"].as_array().unwrap().len(), 0);
    // Next day it is open for everyone, also for those who never dived.
    let env = at(NOON + 86_400_000, &m);
    assert!(a.tick(&env).0);
    let old = a.view(&env, "mina", Some(160 + 1));
    assert_eq!(old["round"]["name"], "Dive 161");
    assert_eq!(old["data"]["dives"]["all"].as_array().unwrap().len(), 2);
    assert_eq!(a.view(&env, "mina", None)["data"]["dives"]["count"], 0);
    assert!(a.change(&env, "mina", Some(161), &add("dives", json!({ "depth": 700, "note": "late" }))).is_err());
}

#[test]
fn members_cannot_go_round_the_rules() {
    let (m, mut a) = (members(), app(dives(), daily()));
    let env = at(NOON, &m);
    let ok = json!({ "depth": 5, "note": "" });
    a.change(&env, "owen", None, &add("dives", ok.clone())).unwrap();
    let id = a.view(&env, "owen", None)["data"]["dives"]["mine"][0]["id"].clone();
    for (by, change) in [
        ("owen", json!({ "op": "add", "key": "dives", "item": ok })), // a second one
        ("noah", json!({ "op": "add", "key": "dives", "item": { "depth": 701, "note": "" } })),
        ("noah", json!({ "op": "add", "key": "dives", "item": { "depth": 1, "note": "", "owner": "mina" } })),
        ("noah", json!({ "op": "edit", "key": "dives", "id": id, "item": { "depth": 1 } })),
        ("mina", json!({ "op": "remove", "key": "dives", "id": id })),
        ("noah", json!({ "op": "add", "key": "nothing", "item": {} })),
        ("noah", json!({ "op": "post", "text": "hi" })), // never asked to post
        ("noah", json!({ "op": "newRound" })),
        ("stranger", json!({ "op": "add", "key": "dives", "item": ok })),
    ] {
        let before = serde_json::to_string(&a).unwrap();
        assert!(a.change(&env, by, None, &[change.clone()]).is_err(), "{by}: {change}");
        assert_eq!(before, serde_json::to_string(&a).unwrap());
    }
    // One bad change undoes the good one before it.
    let mut two = add("dives", json!({ "depth": 5, "note": "" }));
    two.push(json!({ "op": "add", "key": "dives", "item": {} }));
    assert!(a.change(&env, "noah", None, &two).is_err());
    assert_eq!(a.view(&env, "noah", None)["data"]["dives"]["count"], 1);
}

#[test]
fn cards_are_dealt_unseen_and_turns_are_kept() {
    let m = members();
    let deck: Vec<_> = (0..10).map(|n| json!({ "n": n })).collect();
    let data = json!({
        "turn": { "kind": "value", "value": { "t": "member" }, "starts": null, "rules": { "change": { "only": "turn" } } },
        "deck": { "kind": "list", "shape": { "n": { "t": "number" } }, "starts": deck, "rules": { "see": "owner", "shows": "who", "change": { "only": "turn" }, "add": "nobody" } },
        "table": { "kind": "list", "shape": { "n": { "t": "number" } }, "rules": { "from": "deck" } },
    });
    let (mut a, env) = (app(data, json!({})), at(NOON, &m));
    a.change(&env, "mina", None, &[json!({ "op": "shuffle", "key": "deck" }), json!({ "op": "deal", "key": "deck", "to": ["mina", "owen"], "each": 3 }), json!({ "op": "set", "key": "turn", "to": { "id": "owen", "name": "x" } })]).unwrap();
    let mina = a.view(&env, "mina", None);
    assert_eq!(mina["data"]["deck"]["all"].as_array().unwrap().len(), 3);
    assert_eq!(mina["data"]["deck"]["hidden"].as_array().unwrap().len(), 7);
    assert_eq!(mina["data"]["turn"]["name"], "owen");
    let card = mina["data"]["deck"]["mine"][0]["id"].clone();
    let play = |id: &Value| [json!({ "op": "move", "key": "deck", "to": "table", "id": id })];
    assert!(a.change(&env, "mina", None, &play(&card)).is_err(), "not her turn");
    let own = a.view(&env, "owen", None)["data"]["deck"]["mine"][0]["id"].clone();
    assert!(a.change(&env, "owen", None, &play(&card)).is_err(), "not his card");
    assert!(a.change(&env, "owen", None, &add("table", json!({ "n": 1 }))).is_err(), "invented");
    a.change(&env, "owen", None, &play(&own)).unwrap();
    assert_eq!(a.view(&env, "noah", None)["data"]["table"]["all"].as_array().unwrap().len(), 1);
}

#[test]
fn the_machine_draws_chance_and_posts_once() {
    let m = members();
    let mut a = app(dives(), json!({ "posts": true, "round": daily()["round"], "on": [{ "when": { "w": "roundEnds" }, "card": true, "unlessEmpty": "dives" }, { "when": { "w": "every", "a": ["20:00"] }, "post": "Dive!" }] }));
    let env = at(NOON, &m);
    let seen: std::collections::BTreeSet<String> = (0..200).map(|_| a.change(&env, "owen", None, &[json!({ "op": "post", "text": ["", { "chance": 6 }] })]).unwrap()[0].text.clone()).collect();
    assert_eq!(seen.into_iter().collect::<Vec<_>>(), ["1", "2", "3", "4", "5", "6"]);
    a.change(&env, "owen", None, &add("dives", json!({ "depth": 5, "note": "" }))).unwrap();
    assert!(a.tick(&env).1.is_empty());
    let evening = at(NOON + 8 * 3_600_000, &m);
    assert_eq!(a.tick(&evening).1.iter().map(|p| p.text.as_str()).collect::<Vec<_>>(), ["Dive!"]);
    assert!(a.tick(&evening).1.is_empty());
    let morning = at(NOON + 20 * 3_600_000, &m);
    let posts = a.tick(&morning).1;
    assert_eq!((posts.len(), posts[0].card), (1, Some(161)));
    assert!(a.tick(&morning).1.is_empty());
}

#[test]
fn an_update_keeps_data_or_is_refused() {
    let (m, mut a) = (members(), app(dives(), daily()));
    let env = at(NOON, &m);
    a.change(&env, "owen", None, &add("dives", json!({ "depth": 5, "note": "hi" }))).unwrap();
    let with = |f: &dyn Fn(&mut Value)| { let mut v = json!(a.manifest); f(&mut v); serde_json::from_value::<Manifest>(v).unwrap() };
    let more = with(&|v| v["data"]["dives"]["shape"]["place"] = json!({ "t": "optional", "a": { "t": "text" } }));
    assert_eq!(a.update(more, &env).unwrap().view(&env, "owen", None)["data"]["dives"]["mine"][0]["note"], "hi");
    assert!(a.update(with(&|v| v["data"]["dives"]["shape"]["place"] = json!({ "t": "text" })), &env).is_err());
    assert!(a.update(with(&|v| v["data"]["dives"]["shape"]["note"] = json!({ "t": "number" })), &env).is_err());
}

#[test]
fn days_pass_without_a_date_from_the_author() {
    let m = members();
    let mut a = app(dives(), json!({ "round": { "every": "day", "name": "Day {n}", "number": 1 } }));
    a.change(&at(NOON, &m), "owen", None, &add("dives", json!({ "depth": 5, "note": "" }))).unwrap();
    let day = |a: &App, days: i64| a.view(&at(NOON + days * 86_400_000, &m), "mina", None)["round"]["name"].clone();
    assert_eq!((day(&a, 0), day(&a, 1), day(&a, 9)), (json!("Day 1"), json!("Day 2"), json!("Day 10")));
    // The next day is empty, and the day before is closed and open to all.
    let tomorrow = at(NOON + 86_400_000, &m);
    a.tick(&tomorrow);
    assert_eq!(a.view(&tomorrow, "mina", None)["data"]["dives"]["count"], 0);
    assert_eq!(a.view(&tomorrow, "mina", Some(1))["data"]["dives"]["all"].as_array().unwrap().len(), 1);
    // It still counts from the same day after being saved, and after an update.
    let kept: App = serde_json::from_value(serde_json::to_value(&a).unwrap()).unwrap();
    assert_eq!(day(&kept, 3), "Day 4");
    assert_eq!(day(&kept.update(kept.manifest.clone(), &tomorrow).unwrap(), 3), "Day 4");
}

#[test]
fn someone_who_left_keeps_their_id() {
    let mut a = app(json!({ "notes": { "kind": "list", "shape": {}, "rules": {} } }), json!({}));
    let m = members();
    a.change(&at(NOON, &m), "owen", None, &add("notes", json!({}))).unwrap();
    let left: Vec<Member> = m.into_iter().filter(|m| m.id != "owen").collect();
    assert_eq!(a.view(&at(NOON, &left), "mina", None)["data"]["notes"]["all"][0]["owner"], json!({ "id": "owen", "name": "Someone who left" }));
}

/// Data that lasts forever has no round of its own, so its rules follow the round
/// that is open now, whatever round the member's computer names.
#[test]
fn naming_another_round_does_not_get_past_a_rule() {
    let m = members();
    let set = |key: &str, to: Value| json!({ "op": "set", "key": key, "to": to });
    let mut a = app(json!({
        "turn": { "kind": "value", "value": { "t": "member" }, "rules": { "change": { "only": "turn" } } },
        "opens": { "kind": "value", "value": { "t": "moment" }, "rules": {} },
        "points": { "kind": "list", "shape": { "n": { "t": "number" } }, "rules": { "lasts": "forever", "add": { "only": "turn" } } },
        "wishes": { "kind": "list", "shape": { "n": { "t": "number" } }, "rules": { "lasts": "forever", "see": { "owner": true, "everyone": { "w": "at", "a": ["opens"] } } } },
    }), json!({ "round": { "every": "manual", "name": "", "number": 1 } }));
    let env = at(NOON, &m);
    // Round 1 opened long ago and nobody has the turn in it. Round 2 is sealed, and it's Mina's turn.
    a.change(&env, "mina", None, &[set("opens", json!(1)), json!({ "op": "newRound" })]).unwrap();
    a.change(&env, "mina", None, &[set("opens", json!(NOON + 60_000)), set("turn", json!("mina"))]).unwrap();
    a.change(&env, "mina", None, &add("wishes", json!({ "n": 7 }))).unwrap();
    for round in [None, Some(1), Some(2), Some(99)] {
        assert!(a.change(&env, "owen", round, &add("points", json!({ "n": 1 }))).is_err(), "added past the turn in round {round:?}");
        assert_eq!(a.view(&env, "owen", round)["data"]["wishes"]["all"], json!([]), "saw a sealed wish in round {round:?}");
    }
    assert!(a.change(&env, "mina", Some(99), &add("points", json!({ "n": 1 }))).is_err(), "there is no round 99");
    a.change(&env, "mina", Some(1), &add("points", json!({ "n": 1 }))).unwrap();
}

#[test]
fn moving_follows_the_rules_of_where_it_goes() {
    let m = members();
    let card = json!({ "n": { "t": "number" } });
    let mut a = app(json!({
        "shut": { "kind": "value", "value": { "t": "moment" }, "rules": {} },
        "hand": { "kind": "list", "shape": card, "rules": {} },
        "table": { "kind": "list", "shape": card, "rules": { "once": "n", "closes": { "w": "at", "a": ["shut"] } } },
    }), json!({}));
    let env = at(NOON, &m);
    for _ in 0..3 { a.change(&env, "owen", None, &add("hand", json!({ "n": 1 }))).unwrap(); }
    let play = |a: &App| vec![json!({ "op": "move", "key": "hand", "to": "table", "id": a.view(&env, "owen", None)["data"]["hand"]["mine"][0]["id"] })];
    let p = play(&a); a.change(&env, "owen", None, &p).unwrap();
    let p = play(&a); assert!(a.change(&env, "owen", None, &p).unwrap_err().contains("already added that one"));
    a.change(&env, "owen", None, &[json!({ "op": "edit", "key": "hand", "id": play(&a)[0]["id"], "item": { "n": 2 } }), json!({ "op": "set", "key": "shut", "to": NOON })]).unwrap();
    let p = play(&a); assert!(a.change(&env, "owen", None, &p).unwrap_err().contains("closed"));
}

#[test]
fn once_also_holds_for_editing_and_giving() {
    let m = members();
    let mut a = app(json!({ "days": { "kind": "list", "shape": { "day": { "t": "number" }, "note": { "t": "optional", "a": { "t": "text" } } }, "rules": { "once": "day" } } }), json!({}));
    let env = at(NOON, &m);
    for (who, day) in [("owen", 1), ("owen", 2), ("mina", 1)] { a.change(&env, who, None, &add("days", json!({ "day": day }))).unwrap(); }
    let id = |a: &App, who: &str, i: usize| a.view(&env, who, None)["data"]["days"]["mine"][i]["id"].clone();
    let edit = |id: Value, item: Value| vec![json!({ "op": "edit", "key": "days", "id": id, "item": item })];
    let second = id(&a, "owen", 1);
    assert!(a.change(&env, "owen", None, &edit(second.clone(), json!({ "day": 1 }))).is_err());
    a.change(&env, "owen", None, &edit(second.clone(), json!({ "note": "still day 2" }))).unwrap();
    let first = id(&a, "owen", 0);
    assert!(a.change(&env, "owen", None, &[json!({ "op": "give", "key": "days", "id": first, "to": "mina" })]).is_err());
    a.change(&env, "owen", None, &[json!({ "op": "give", "key": "days", "id": second, "to": "mina" })]).unwrap();
}

#[test]
fn a_limit_for_each_member_has_no_way_around() {
    let m = members();
    let mut a = app(json!({ "one": { "kind": "list", "shape": { "n": { "t": "number" } }, "rules": { "perMember": 1, "change": "anyone" }, "starts": [{ "n": 1 }, { "n": 2 }, { "n": 3 }, { "n": 4 }] } }), json!({}));
    let env = at(NOON, &m);
    let deal = |to: Value, each: Value| vec![json!({ "op": "deal", "key": "one", "to": to, "each": each })];
    // Belonging to nobody, so it wouldn't count.
    assert!(a.change(&env, "owen", None, &[json!({ "op": "add", "key": "one", "item": { "n": 9 }, "unowned": true })]).is_err());
    // Two at once, or the same person twice.
    assert!(a.change(&env, "owen", None, &deal(json!(["mina"]), json!(2))).unwrap_err().contains("already added yours"));
    assert!(a.change(&env, "owen", None, &deal(json!(["mina", "mina"]), json!(1))).is_err());
    a.change(&env, "owen", None, &deal(json!(["mina", "owen"]), json!(1))).unwrap();
    assert!(a.change(&env, "owen", None, &deal(json!(["owen"]), json!(1))).is_err());
    // Giving yours to nobody, to make room for another.
    let mine = a.view(&env, "owen", None)["data"]["one"]["mine"][0]["id"].clone();
    assert!(a.change(&env, "owen", None, &[json!({ "op": "give", "key": "one", "id": mine, "to": null })]).is_err());
}

#[test]
fn dealing_once_holds_and_an_endless_deal_ends() {
    let m = members();
    let mut a = app(json!({ "cards": { "kind": "list", "shape": { "n": { "t": "number" } }, "rules": { "once": "n", "change": "anyone" }, "starts": [{ "n": 1 }, { "n": 1 }] } }), json!({}));
    let env = at(NOON, &m);
    let deal = |to: Value, each: Value| vec![json!({ "op": "deal", "key": "cards", "to": to, "each": each })];
    assert!(a.change(&env, "owen", None, &deal(json!(["mina"]), json!(2))).unwrap_err().contains("already added that one"));
    a.change(&env, "owen", None, &deal(json!(["mina", "owen"]), json!(1))).unwrap();
    // Nobody to deal to, eighteen quintillion times.
    let (done, wait) = std::sync::mpsc::channel();
    let mut b = a.clone();
    let changes = deal(json!([]), json!(u64::MAX));
    std::thread::spawn(move || { let m = members(); let _ = done.send(b.change(&at(NOON, &m), "owen", None, &changes).is_ok()); });
    assert_eq!(wait.recv_timeout(std::time::Duration::from_secs(5)), Ok(true), "the deal never ended");
}
