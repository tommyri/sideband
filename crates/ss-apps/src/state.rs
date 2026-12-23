//! One app's data in one place: a server, or a test room.
use crate::{
    file::Manifest,
    new_id, random,
    rules::{Kept, Kind, See, When, Who, fits, show, show_item, time_of, valid},
};
use chrono::{NaiveDate, TimeZone};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Serialize, Deserialize)]
pub struct Member {
    pub id: String,
    pub name: String,
    /// Has the Manage server right.
    #[serde(default)]
    pub manager: bool,
}
pub struct Env<'a> {
    pub now: i64,
    /// Minutes ahead of UTC, for days and daily times.
    pub zone: i32,
    pub members: &'a [Member],
}
impl Env<'_> {
    fn local(&self, at: i64) -> chrono::NaiveDateTime {
        chrono::Utc.timestamp_millis_opt(at + i64::from(self.zone) * 60_000).single().unwrap_or_default().naive_utc()
    }
    fn person(&self, id: &str) -> Value {
        let name = self.members.iter().find(|m| m.id == id).map_or("Someone who left", |m| &m.name);
        json!({ "id": id, "name": name })
    }
    fn ids(&self) -> Vec<&str> { self.members.iter().map(|m| m.id.as_str()).collect() }
    fn manager(&self, id: &str) -> bool { self.members.iter().any(|m| m.id == id && m.manager) }
}
/// A message the app wants to write in its channel.
#[derive(Debug, Clone, PartialEq)]
pub struct Post { pub text: String, pub card: Option<i64> }

#[derive(Clone, Serialize, Deserialize)]
struct Item { id: String, owner: Option<String>, at: i64, value: Value }
#[derive(Clone, Default, Serialize, Deserialize)]
struct Store {
    #[serde(default)] lists: BTreeMap<String, Vec<Item>>,
    #[serde(default)] values: BTreeMap<String, Value>,
    #[serde(default)] fired: BTreeMap<usize, i64>,
    #[serde(default)] closed: bool,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct App {
    pub manifest: Manifest,
    #[serde(default)] always: Store,
    #[serde(default)] rounds: BTreeMap<i64, Store>,
    #[serde(default)] round: i64,
    /// The day the app came here. Days are counted from it when the author gives no date.
    #[serde(default)] began: String,
}

impl App {
    pub fn new(manifest: Manifest, env: &Env) -> Self {
        let mut app = Self { round: manifest.round.as_ref().map_or(0, |r| r.number), manifest, always: Store::default(), rounds: BTreeMap::new(), began: String::new() };
        app.ready(env);
        app
    }
    /// The same data under a new version of the app. Refused when the new
    /// version can't read what is already kept.
    pub fn update(&self, manifest: Manifest, env: &Env) -> Result<Self, String> {
        let mut next = self.clone();
        for (key, kept) in manifest.data.iter().filter(|(_, k)| k.kind == "list") {
            for store in std::iter::once(&mut next.always).chain(next.rounds.values_mut()) {
                for item in store.lists.get_mut(key).into_iter().flatten() {
                    // Fields the new version dropped are forgotten.
                    if let Some(o) = item.value.as_object_mut() { o.retain(|k, _| kept.shape.contains_key(k)) }
                    fits(&kept.shape, &mut item.value, &[]).map_err(|e| format!("This version can't read the “{key}” kept by the old one ({e})"))?;
                }
            }
        }
        for (key, kept) in manifest.data.iter().filter(|(_, k)| k.kind == "value") {
            for store in std::iter::once(&mut next.always).chain(next.rounds.values_mut()) {
                if store.values.get_mut(key).is_some_and(|v| !v.is_null() && kept.value.as_ref().is_some_and(|k| valid(k, v, &[]).is_err())) {
                    return Err(format!("This version can't read the “{key}” kept by the old one."));
                }
            }
        }
        next.manifest = manifest;
        next.ready(env);
        Ok(next)
    }

    // ---------- Rounds
    /// The round that is open now.
    pub fn today(&self, env: &Env) -> i64 {
        match &self.manifest.round {
            Some(r) if r.every == "day" => {
                let from = [&r.on, &self.began].iter().find_map(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()).unwrap_or_else(|| env.local(env.now).date());
                r.number + (env.local(env.now).date() - from).num_days()
            }
            Some(_) => self.round,
            None => 0,
        }
    }
    fn round_name(&self, n: i64) -> String {
        self.manifest.round.as_ref().map_or(String::new(), |r| if r.name.is_empty() { format!("Round {n}") } else { r.name.replace("{n}", &n.to_string()) })
    }
    /// Makes sure today's round and all starting data exist.
    fn ready(&mut self, env: &Env) -> bool {
        let mut changed = false;
        if self.began.is_empty() { self.began = env.local(env.now).date().to_string(); changed = true }
        let today = self.today(env);
        if self.manifest.round.is_some() && !self.rounds.contains_key(&today) { self.rounds.insert(today, Store::default()); changed = true }
        let manifest = self.manifest.clone();
        for (key, kept) in &manifest.data {
            let store = if kept.in_round(&manifest) { self.rounds.get_mut(&today).expect("made above") } else { &mut self.always };
            match kept.kind.as_str() {
                "list" if !store.lists.contains_key(key) => {
                    let items = kept.starts.as_array().into_iter().flatten().map(|v| Item { id: new_id(), owner: None, at: env.now, value: v.clone() }).collect();
                    store.lists.insert(key.clone(), items); changed = true;
                }
                "value" if !store.values.contains_key(key) => { store.values.insert(key.clone(), kept.starts.clone()); changed = true }
                _ => {}
            }
        }
        changed
    }
    fn store(&self, kept: &Kept, round: i64) -> Option<&Store> {
        if kept.in_round(&self.manifest) { self.rounds.get(&round) } else { Some(&self.always) }
    }
    fn items(&self, key: &str, round: i64) -> &[Item] {
        self.manifest.data.get(key).and_then(|k| self.store(k, round)).and_then(|s| s.lists.get(key)).map_or(&[], Vec::as_slice)
    }
    fn value(&self, key: &str, round: i64) -> &Value {
        self.manifest.data.get(key).and_then(|k| self.store(k, round)).and_then(|s| s.values.get(key)).unwrap_or(&Value::Null)
    }

    // ---------- Rules
    /// The round whose times and turns decide. What lasts forever follows the open
    /// one, so nobody gets past a rule by naming another round.
    fn ruled_by(&self, kept: &Kept, round: i64, env: &Env) -> i64 {
        if kept.in_round(&self.manifest) { round } else { self.today(env) }
    }
    /// Can `by` put this in the list now? The same for adding and moving.
    fn takes(&self, key: &str, kept: &Kept, n: i64, by: &str, owner: Option<&str>, value: &Value, env: &Env) -> Result<(), String> {
        if kept.in_round(&self.manifest) && (n != self.today(env) || self.rounds.get(&n).is_none_or(|r| r.closed)) { return Err("This round has closed.".into()) }
        if kept.rules.closes.as_ref().is_some_and(|w| self.holds(w, n, by, env)) { return Err("This has closed.".into()) }
        self.room_for(key, kept, n, owner)?;
        self.once(key, kept, n, owner, value, "")
    }
    /// What belongs to nobody isn't counted, so it can't be made where counting matters.
    fn counted(&self, key: &str, kept: &Kept) -> Result<(), String> {
        if kept.rules.per_member.is_none() && kept.rules.once.is_none() { return Ok(()) }
        Err(format!("Everything in “{key}” must belong to someone, because it has a limit for each member."))
    }
    /// `but` is the thing itself, when it's already there.
    fn once(&self, key: &str, kept: &Kept, n: i64, owner: Option<&str>, value: &Value, but: &str) -> Result<(), String> {
        let (Some(field), Some(_)) = (&kept.rules.once, owner) else { return Ok(()) };
        if self.items(key, n).iter().any(|i| i.id != but && i.owner.as_deref() == owner && i.value[field] == value[field]) { return Err(ONCE.into()) }
        Ok(())
    }
    fn holds(&self, when: &When, round: i64, viewer: &str, env: &Env) -> bool {
        let has = |id: &str| self.items(when.key(), round).iter().any(|i| i.owner.as_deref() == Some(id));
        match when.w.as_str() {
            "any" => when.inner().iter().any(|w| self.holds(w, round, viewer, env)),
            "submitted" => has(viewer),
            "allSubmitted" => !env.members.is_empty() && env.members.iter().all(|m| has(&m.id)),
            "roundEnds" => self.rounds.get(&round).is_some_and(|r| r.closed),
            "at" => self.value(when.key(), round).as_i64().is_some_and(|t| t > 0 && env.now >= t),
            _ => false,
        }
    }
    fn sees(&self, kept: &Kept, item: &Item, round: i64, viewer: &str, env: &Env) -> bool {
        let round = self.ruled_by(kept, round, env);
        let owns = item.owner.as_deref() == Some(viewer);
        match &kept.rules.see {
            None => true,
            Some(See::Word(w)) => w == "everyone" || (w == "owner" && owns),
            Some(See::Listed { listed }) => owns || item.value[listed].as_str() == Some(viewer) || item.value[listed].as_array().is_some_and(|a| a.iter().any(|v| v.as_str() == Some(viewer))),
            Some(See::Until { everyone }) => owns || self.holds(everyone, round, viewer, env),
        }
    }
    fn sees_value(&self, kept: &Kept, round: i64, viewer: &str, env: &Env) -> bool {
        let round = self.ruled_by(kept, round, env);
        match &kept.rules.see {
            None => true,
            Some(See::Word(w)) => w == "everyone",
            Some(See::Until { everyone }) => self.holds(everyone, round, viewer, env),
            Some(See::Listed { .. }) => false,
        }
    }
    fn may(&self, who: Option<&Who>, or: &str, by: &str, owner: Option<&str>, round: i64, env: &Env) -> bool {
        let word = |w: &str| match w {
            "anyone" => true,
            "owner" => owner == Some(by),
            "manager" => env.manager(by),
            _ => false,
        };
        match who {
            None => word(or),
            Some(Who::Word(w)) => word(w),
            Some(Who::Only { only }) => { let now = self.value(only, round); now.is_null() || now.as_str() == Some(by) }
        }
    }

    // ---------- What one member may know. Everything that leaves goes through here.
    pub fn view(&self, env: &Env, viewer: &str, round: Option<i64>) -> Value {
        let today = self.today(env);
        let n = round.unwrap_or(today);
        let person = |id: &str| env.person(id);
        let mut data = Map::new();
        for (key, kept) in &self.manifest.data {
            let shown = match kept.kind.as_str() {
                "list" => {
                    let every = self.items(key, n);
                    let (mut all, mut hidden) = (Vec::new(), Vec::new());
                    for item in every {
                        if self.sees(kept, item, n, viewer, env) {
                            let mut v = show_item(Some(&kept.shape), &item.value, &person);
                            v["id"] = item.id.clone().into();
                            v["at"] = item.at.into();
                            v["owner"] = item.owner.as_deref().map_or(Value::Null, person);
                            all.push(v);
                        } else { hidden.push(item) }
                    }
                    let mine: Vec<_> = all.iter().filter(|i| i["owner"]["id"] == viewer).cloned().collect();
                    let shows = kept.rules.shows.as_deref();
                    let count = if shows.is_some() || hidden.is_empty() { every.len() } else { all.len() };
                    // In member order, so the order of arrival doesn't leak.
                    let who: Vec<_> = env.members.iter().filter(|m| (shows == Some("who") || hidden.is_empty()) && every.iter().any(|i| i.owner.as_ref() == Some(&m.id))).map(|m| env.person(&m.id)).collect();
                    let hidden: Vec<_> = if shows == Some("who") {
                        env.members.iter().map(|m| Some(m.id.as_str())).chain([None]).flat_map(|o| hidden.iter().filter(move |i| i.owner.as_deref() == o)).map(|i| json!({ "owner": i.owner.as_deref().map(person) })).collect()
                    } else { vec![] };
                    json!({ "all": all, "mine": mine, "count": count, "who": who, "hidden": hidden })
                }
                "value" if self.sees_value(kept, n, viewer, env) => kept.value.as_ref().map_or(Value::Null, |k| show(&json!(k), self.value(key, n), &person)),
                _ => Value::Null,
            };
            data.insert(key.clone(), shown);
        }
        json!({
            "data": data, "me": env.person(viewer), "now": env.now,
            "members": env.members.iter().map(|m| env.person(&m.id)).collect::<Vec<_>>(),
            "round": { "number": n, "name": self.round_name(n), "today": today, "closed": self.manifest.round.is_some() && self.rounds.get(&n).is_none_or(|r| r.closed) },
            "rounds": self.rounds.keys().rev().take(60).map(|r| json!({ "number": r, "name": self.round_name(*r) })).collect::<Vec<_>>(),
        })
    }
    /// Everything `viewer` may not see right now, to prove that it isn't sent.
    pub fn sealed(&self, env: &Env, viewer: &str) -> Vec<String> {
        let mut out = Vec::new();
        let rounds: Vec<i64> = if self.rounds.is_empty() { vec![0] } else { self.rounds.keys().copied().collect() };
        for (key, kept) in &self.manifest.data { for r in &rounds { for i in self.items(key, *r) {
            if !self.sees(kept, i, *r, viewer, env) { out.push(i.id.clone()); }
        } } }
        out
    }

    // ---------- Changes. All of them, or none.
    pub fn change(&mut self, env: &Env, by: &str, round: Option<i64>, changes: &[Value]) -> Result<Vec<Post>, String> {
        if !env.members.iter().any(|m| m.id == by) { return Err("You're not a member here.".into()) }
        if changes.len() > 200 { return Err("That's too many changes at once.".into()) }
        let mut next = self.clone();
        next.ready(env);
        let n = round.unwrap_or_else(|| next.today(env));
        if next.manifest.round.is_some() && !next.rounds.contains_key(&n) { return Err("There is no such round.".into()) }
        let mut posts = Vec::new();
        for c in changes { next.apply(env, by, n, c, &mut posts)?; }
        if serde_json::to_vec(&next).map_or(true, |v| v.len() > 8 * 1024 * 1024) { return Err("This app has no more room.".into()) }
        *self = next;
        Ok(posts)
    }
    fn apply(&mut self, env: &Env, by: &str, n: i64, c: &Value, posts: &mut Vec<Post>) -> Result<(), String> {
        let word = |k: &str| c[k].as_str().unwrap_or("").to_owned();
        let (op, key, id) = (word("op"), word("key"), word("id"));
        if op == "post" {
            if !self.manifest.posts { return Err("Add posts: true to the app before it can write in a channel.".into()) }
            posts.push(Post { text: words(&c["text"])?, card: (c["card"] == true).then_some(n) });
            return Ok(());
        }
        if op == "newRound" {
            if self.manifest.round.as_ref().is_none_or(|r| r.every != "manual") { return Err("newRound() needs round: { every: 'manual' }.".into()) }
            if n != self.round { return Err("That round is already over.".into()) }
            self.next_round(env); return Ok(());
        }
        let kept = self.manifest.data.get(&key).cloned().ok_or_else(|| format!("There is no data called “{key}”."))?;
        let n = self.ruled_by(&kept, n, env);
        if kept.in_round(&self.manifest) && (n != self.today(env) || self.rounds.get(&n).is_none_or(|r| r.closed)) { return Err("This round has closed.".into()) }
        if kept.rules.closes.as_ref().is_some_and(|w| self.holds(w, n, by, env)) { return Err("This has closed.".into()) }
        let ids = env.ids();
        if kept.kind == "value" {
            let kind = kept.value.as_ref().expect("checked");
            if !self.may(kept.rules.change.as_ref(), "anyone", by, None, n, env) { return Err("It's not yours to change right now.".into()) }
            let mut to = match op.as_str() {
                "set" => c["to"].clone(),
                "more" => { let add = c["by"].as_f64().ok_or("Expected a number.")?; number(self.value(&key, n).as_f64().unwrap_or(0.0) + add) }
                _ => return Err(format!("{op}() doesn't work on “{key}”.")),
            };
            if !(to.is_null() && kept.starts.is_null()) { valid(kind, &mut to, &ids)?; }
            self.edit_store(&kept, n).values.insert(key, to);
            return Ok(());
        }
        if kept.kind != "list" { return Err(format!("“{key}” is only on this device.")) }
        let at = |app: &Self| app.items(&key, n).iter().position(|i| i.id == id && app.sees(&kept, i, n, by, env)).ok_or("That isn't there any more.");
        match op.as_str() {
            "add" => {
                if kept.rules.from.is_some() { return Err(format!("Things only get to “{key}” by being moved there.")) }
                if !self.may(kept.rules.add.as_ref(), "anyone", by, Some(by), n, env) { return Err("You can't add to this right now.".into()) }
                let mut value = c["item"].clone();
                fits(&kept.shape, &mut value, &ids)?;
                let owner = (!c["unowned"].as_bool().unwrap_or(false)).then(|| by.to_owned());
                if owner.is_none() { self.counted(&key, &kept)? }
                self.takes(&key, &kept, n, by, owner.as_deref(), &value, env)?;
                let item = Item { id: new_id(), owner, at: env.now, value };
                self.list(&kept, n, &key).push(item);
            }
            "edit" | "give" | "remove" => {
                let i = at(self)?;
                let owner = self.items(&key, n)[i].owner.clone();
                let rule = if op == "remove" { &kept.rules.remove } else { &kept.rules.change };
                if !self.may(rule.as_ref(), "owner", by, owner.as_deref(), n, env) { return Err("It's not yours to change right now.".into()) }
                match op.as_str() {
                    "remove" => { self.list(&kept, n, &key).remove(i); }
                    "give" => {
                        let to = person_id(&c["to"], &ids)?;
                        if to.is_none() { self.counted(&key, &kept)? }
                        self.room_for(&key, &kept, n, to.as_deref())?;
                        self.once(&key, &kept, n, to.as_deref(), &self.items(&key, n)[i].value, &id)?;
                        self.list(&kept, n, &key)[i].owner = to;
                    }
                    _ => {
                        let mut value = self.items(&key, n)[i].value.clone();
                        for (k, v) in c["item"].as_object().ok_or("Expected an item.")? { value[k] = v.clone(); }
                        fits(&kept.shape, &mut value, &ids)?;
                        self.once(&key, &kept, n, owner.as_deref(), &value, &id)?;
                        self.list(&kept, n, &key)[i].value = value;
                    }
                }
            }
            "move" => {
                let i = at(self)?;
                let to = word("to");
                let target = self.manifest.data.get(&to).cloned().filter(|k| k.kind == "list" && k.shape == kept.shape).ok_or("Both lists must hold the same kind of thing.")?;
                if target.rules.from.as_ref().is_some_and(|f| *f != key) { return Err(format!("“{to}” only takes things from “{}”.", target.rules.from.unwrap_or_default())) }
                let owner = self.items(&key, n)[i].owner.clone();
                if !self.may(kept.rules.change.as_ref(), "owner", by, owner.as_deref(), n, env) || !self.may(target.rules.add.as_ref(), "anyone", by, Some(by), self.ruled_by(&target, n, env), env) { return Err("It's not yours to move right now.".into()) }
                let there = self.ruled_by(&target, n, env);
                self.takes(&to, &target, there, by, owner.as_deref(), &self.items(&key, n)[i].value, env)?;
                let item = self.list(&kept, n, &key).remove(i);
                self.list(&target, there, &to).push(item);
            }
            "shuffle" | "deal" => {
                if !self.may(kept.rules.change.as_ref(), "manager", by, None, n, env) { return Err("You can't deal from this right now.".into()) }
                if op == "shuffle" {
                    let list = self.list(&kept, n, &key);
                    if c["again"] == true { list.iter_mut().for_each(|i| i.owner = None) }
                    for i in (1..list.len()).rev() { list.swap(i, random(i as u64 + 1) as usize) }
                    // New ids, so nobody can follow a card they have seen.
                    list.iter_mut().for_each(|i| i.id = new_id());
                } else {
                    let to: Vec<_> = c["to"].as_array().ok_or("Expected members.")?.iter().map(|m| person_id(m, &ids)).collect::<Result<_, _>>()?;
                    let each = c["each"].as_u64().unwrap_or(1) as usize;
                    let mut free: Vec<usize> = self.items(&key, n).iter().enumerate().filter(|(_, i)| i.owner.is_none()).map(|(i, _)| i).collect();
                    if free.len() < each.saturating_mul(to.len()) { return Err("There aren't enough left to deal.".into()) }
                    // Without this, dealing nothing to nobody could go on for ever.
                    if to.is_empty() { return Ok(()) }
                    let once = kept.rules.once.clone();
                    let list = self.list(&kept, n, &key);
                    let (mut has, mut seen) = (HashMap::<String, usize>::new(), HashSet::<(String, String)>::new());
                    for i in list.iter() { if let Some(o) = &i.owner {
                        *has.entry(o.clone()).or_default() += 1;
                        if let Some(f) = &once { seen.insert((o.clone(), i.value[f].to_string())); }
                    } }
                    for _ in 0..each { for who in &to {
                        let i = free.pop().expect("counted");
                        let who = who.clone().ok_or("Expected members.")?;
                        let count = has.entry(who.clone()).or_default();
                        *count += 1;
                        if let Some(max) = kept.rules.per_member.filter(|max| *count > *max) { return Err(too_many(max)) }
                        if let Some(f) = &once { if !seen.insert((who.clone(), list[i].value[f].to_string())) { return Err(ONCE.into()) } }
                        list[i].owner = Some(who);
                    } }
                }
            }
            _ => return Err(format!("{op}() doesn't work on “{key}”.")),
        }
        Ok(())
    }
    fn room_for(&self, key: &str, kept: &Kept, n: i64, owner: Option<&str>) -> Result<(), String> {
        let items = self.items(key, n);
        if items.len() >= kept.rules.limit.unwrap_or(2000).min(5000) { return Err("There's no more room here.".into()) }
        if let (Some(max), Some(owner)) = (kept.rules.per_member, owner) {
            if items.iter().filter(|i| i.owner.as_deref() == Some(owner)).count() >= max { return Err(too_many(max)) }
        }
        Ok(())
    }
    fn edit_store(&mut self, kept: &Kept, n: i64) -> &mut Store {
        if kept.in_round(&self.manifest) { self.rounds.entry(n).or_default() } else { &mut self.always }
    }
    fn list(&mut self, kept: &Kept, n: i64, key: &str) -> &mut Vec<Item> { self.edit_store(kept, n).lists.entry(key.to_owned()).or_default() }
    fn next_round(&mut self, env: &Env) {
        if let Some(r) = self.rounds.get_mut(&self.round) { r.closed = true }
        self.round += 1;
        self.ready(env);
    }

    // ---------- Time passing, also when everyone is offline
    pub fn tick(&mut self, env: &Env) -> (bool, Vec<Post>) {
        let mut changed = self.ready(env);
        let mut posts = Vec::new();
        let today = self.today(env);
        for (n, round) in &mut self.rounds { if *n < today && !round.closed { round.closed = true; changed = true } }
        let rounds: Vec<i64> = if self.manifest.round.is_some() { self.rounds.keys().copied().collect() } else { vec![0] };
        for (i, h) in self.manifest.on.clone().iter().enumerate() {
            let daily = h.when.w == "every";
            for n in &rounds {
                if daily && *n != today { continue }
                let stamp = if daily {
                    let local = env.local(env.now);
                    let day = i64::from(chrono::Datelike::num_days_from_ce(&local.date()));
                    let minute = i64::from(chrono::Timelike::num_seconds_from_midnight(&local.time())) / 60;
                    if time_of(h.when.key()).is_none_or(|t| minute < t) { continue }
                    day
                } else { 1 };
                let store = if self.manifest.round.is_some() { self.rounds.get(n) } else { Some(&self.always) };
                if store.is_some_and(|s| s.fired.get(&i).is_some_and(|f| *f >= stamp)) || (!daily && !self.holds(&h.when, *n, "", env)) { continue }
                changed = true;
                // Don't announce a daily time that had already passed when the app arrived.
                let first = daily && self.always.fired.insert(1000 + i, stamp).is_none() && self.rounds.values().all(|r| !r.fired.contains_key(&i)) && !self.always.fired.contains_key(&i);
                if self.manifest.round.is_some() { self.rounds.entry(*n).or_default().fired.insert(i, stamp); } else { self.always.fired.insert(i, stamp); }
                if first && time_of(h.when.key()).is_some_and(|t| (env.local(env.now).time() - chrono::NaiveTime::from_num_seconds_from_midnight_opt((t * 60) as u32, 0).unwrap_or_default()).num_minutes() > 1) { continue }
                if h.unless_empty.as_ref().is_some_and(|k| self.items(k, *n).is_empty()) { continue }
                for (key, to) in &h.set { if let Some(kept) = self.manifest.data.get(key).cloned().filter(|k| k.kind == "value") {
                    let mut to = to.clone();
                    if to.is_null() || kept.value.as_ref().is_some_and(|k| valid(k, &mut to, &[]).is_ok()) { self.edit_store(&kept, *n).values.insert(key.clone(), to); }
                } }
                if h.card || h.post.is_some() {
                    let text = h.post.as_ref().map_or(Ok(self.round_name(*n)), words).unwrap_or_default();
                    posts.push(Post { text, card: h.card.then_some(*n) });
                }
                if h.new_round && self.manifest.round.as_ref().is_some_and(|r| r.every == "manual") && *n == self.round { self.next_round(env) }
            }
        }
        (changed, posts)
    }
}
fn number(n: f64) -> Value { if n.fract() == 0.0 && n.abs() < 9e15 { (n as i64).into() } else { json!(n) } }
fn person_id(v: &Value, ids: &[&str]) -> Result<Option<String>, String> {
    let mut v = v.clone();
    valid(&Kind { t: "member".into(), a: Value::Null, b: Value::Null }, &mut v, ids)?;
    Ok(v.as_str().map(str::to_owned))
}
const ONCE: &str = "You've already added that one.";
fn too_many(max: usize) -> String {
    if max == 1 { "You've already added yours.".into() } else { format!("You can only have {max} of these.") }
}
/// Text, or parts of text where `{ chance: 6 }` is drawn here.
fn words(v: &Value) -> Result<String, String> {
    let mut out = String::new();
    for part in v.as_array().map_or(std::slice::from_ref(v), Vec::as_slice) {
        match part {
            Value::String(s) => out.push_str(s),
            Value::Number(n) => out.push_str(&n.to_string()),
            Value::Null => {}
            p => { let sides = p["chance"].as_u64().filter(|s| (1..=1_000_000_000).contains(s)).ok_or("A message is made of text and numbers.")?; out.push_str(&(random(sides) + 1).to_string()) }
        }
    }
    if out.chars().count() > 1500 { return Err("That message is too long.".into()) }
    Ok(out)
}
