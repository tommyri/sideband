//! A test room without a window: one JSON request per line in, one answer out.
//! The docs use it to play every example against the real rules.
#![allow(clippy::all, clippy::pedantic)]
use serde_json::{Value, json};
use ss_apps::{App, Env, Member};
use std::io::{BufRead, Write};

fn main() {
    let members: Vec<Member> = [("you", "Alex", true), ("mina", "Mina", false), ("owen", "Owen", false), ("jules", "Jules", false)]
        .map(|(id, name, manager)| Member { id: id.into(), name: name.into(), manager })
        .to_vec();
    // Fixed, so a check gives the same answer every day: 23 December 2026, 12:00 UTC.
    const NOON: i64 = 1_798_027_200_000;
    let mut now = NOON;
    let mut app: Option<App> = None;
    for line in std::io::stdin().lock().lines() {
        let q: Value = serde_json::from_str(&line.unwrap()).unwrap();
        if !q["open"].is_null() { now = NOON }
        now += q["later"].as_i64().unwrap_or(0) * 60_000;
        let env = Env { now, zone: 0, members: &members };
        let mut said = Vec::new();
        let mut answer = json!({});
        if !q["open"].is_null() {
            match serde_json::from_value(q["open"].clone()) {
                Ok(m) => app = Some(App::new(m, &env)),
                Err(e) => answer["error"] = e.to_string().into(),
            }
        }
        if let Some(a) = &mut app {
            if let Some(changes) = q["changes"].as_array() {
                match a.change(&env, q["by"].as_str().unwrap_or(""), q["round"].as_i64(), changes) {
                    Ok(p) => said.extend(p),
                    Err(e) => answer["error"] = e.into(),
                }
            }
            said.extend(a.tick(&env).1);
            answer["said"] = said.iter().map(|p| json!({ "text": p.text, "card": p.card })).collect();
            answer["now"] = now.into();
            for m in &members { answer["looks"][&m.id] = a.view(&env, &m.id, q["round"].as_i64()); }
        }
        println!("{answer}");
        std::io::stdout().flush().unwrap();
    }
}
