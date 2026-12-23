//! What an app declares about its data: shapes, and who may do and see what.
use crate::file::Manifest;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// `{ t: 'number', a: { min, max } }`, as the SDK writes it.
#[derive(Clone, Serialize, Deserialize)]
pub struct Kind {
    pub t: String,
    #[serde(default)]
    pub a: Value,
    #[serde(default)]
    pub b: Value,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct When {
    pub w: String,
    #[serde(default)]
    pub a: Vec<Value>,
}
impl When {
    pub fn inner(&self) -> Vec<When> {
        self.a.iter().filter_map(|v| serde_json::from_value(v.clone()).ok()).collect()
    }
    pub fn key(&self) -> &str {
        self.a.first().and_then(Value::as_str).unwrap_or("")
    }
    pub fn check(&self, m: &Manifest) -> Result<(), String> {
        let is = |kind: &str| m.data.get(self.key()).is_some_and(|k| k.kind == kind);
        match self.w.as_str() {
            "any" if self.inner().len() == self.a.len() => self.inner().iter().try_for_each(|w| w.check(m)),
            "submitted" | "allSubmitted" if is("list") => Ok(()),
            "at" if is("value") => Ok(()),
            "roundEnds" if m.round.is_some() => Ok(()),
            "roundEnds" => Err("roundEnds() needs a round.".into()),
            "every" if time_of(self.key()).is_some() => Ok(()),
            "every" => Err("every() takes a time such as every('20:00').".into()),
            w => Err(format!("{w}({}) doesn't match anything in data.", self.key())),
        }
    }
}
/// Minutes after midnight.
pub fn time_of(text: &str) -> Option<i64> {
    let (h, m) = text.split_once(':')?;
    let (h, m): (i64, i64) = (h.parse().ok()?, m.parse().ok()?);
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Who {
    Word(String),
    /// The member kept in this value, or anyone while it is empty.
    Only { only: String },
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum See {
    Word(String),
    Listed { listed: String },
    Until { everyone: When },
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Rules {
    pub add: Option<Who>,
    pub change: Option<Who>,
    pub remove: Option<Who>,
    pub see: Option<See>,
    pub shows: Option<String>,
    pub from: Option<String>,
    pub closes: Option<When>,
    pub limit: Option<usize>,
    pub per_member: Option<usize>,
    pub once: Option<String>,
    pub lasts: Option<String>,
}
impl Rules {
    pub fn hides(&self) -> bool {
        !matches!(&self.see, None) && !matches!(&self.see, Some(See::Word(w)) if w == "everyone")
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Kept {
    pub kind: String,
    #[serde(default)]
    pub shape: Map<String, Value>,
    #[serde(default)]
    pub value: Option<Kind>,
    #[serde(default)]
    pub rules: Rules,
    #[serde(default)]
    pub starts: Value,
}
impl Kept {
    pub fn in_round(&self, m: &Manifest) -> bool {
        m.round.is_some() && self.rules.lasts.as_deref() != Some("forever")
    }
    pub fn check(&self, key: &str, m: &Manifest) -> Result<(), String> {
        let bad = |why: &str| Err(format!("data.{key}: {why}"));
        let words = ["anyone", "owner", "manager", "nobody"];
        for who in [&self.rules.add, &self.rules.change, &self.rules.remove].into_iter().flatten() {
            match who {
                Who::Word(w) if !words.contains(&w.as_str()) => return bad("add, change and remove take 'anyone', 'owner', 'manager', 'nobody' or { only: '…' }."),
                Who::Only { only } if !m.data.get(only).is_some_and(|k| k.kind == "value") => return bad(&format!("there is no value called “{only}”.")),
                _ => {}
            }
        }
        match &self.rules.see {
            Some(See::Word(w)) if !["everyone", "owner", "nobody"].contains(&w.as_str()) => return bad("see takes 'everyone', 'owner', 'nobody', { owner, everyone } or { listed }."),
            Some(See::Listed { listed }) if !self.shape.contains_key(listed) => return bad(&format!("there is no field called “{listed}”.")),
            Some(See::Until { everyone }) => everyone.check(m)?,
            _ => {}
        }
        if let Some(w) = &self.rules.closes { w.check(m)?; }
        if self.rules.from.as_ref().is_some_and(|f| !m.data.get(f).is_some_and(|k| k.kind == "list")) {
            return bad("from must name another list.");
        }
        match self.kind.as_str() {
            "list" => {
                for (field, kind) in &self.shape { kind_of(kind).and_then(|k| known(&k)).map_err(|e| format!("data.{key}.{field}: {e}"))?; }
                for item in self.starts.as_array().into_iter().flatten() {
                    fits(&self.shape, &mut item.clone(), &[]).map_err(|e| format!("data.{key} starts: {e}"))?;
                }
                Ok(())
            }
            "value" => {
                let Some(kind) = &self.value else { return bad("it needs a kind.") };
                known(kind)?;
                if self.starts.is_null() { return Ok(()) }
                valid(kind, &mut self.starts.clone(), &[]).map_err(|e| format!("data.{key} starts: {e}"))
            }
            "personal" => Ok(()),
            _ => bad("unknown kind of data."),
        }
    }
}
fn kind_of(v: &Value) -> Result<Kind, String> {
    serde_json::from_value(v.clone()).map_err(|_| "this isn't a kind of value.".into())
}
fn known(kind: &Kind) -> Result<(), String> {
    match kind.t.as_str() {
        "text" | "number" | "yesNo" | "moment" | "choice" | "member" | "members" | "ink" => Ok(()),
        "optional" => known(&kind_of(&kind.a)?),
        "many" => kind.a.as_object().into_iter().flatten().try_for_each(|(_, v)| known(&kind_of(v)?)),
        t => Err(format!("“{t}” isn't a kind of value.")),
    }
}

/// Checks a value and puts it in the form that is kept: members become ids,
/// and `{ chance: 6 }` becomes a number that this machine draws.
pub fn valid(kind: &Kind, v: &mut Value, members: &[&str]) -> Result<(), String> {
    let least = kind.a["min"].as_f64();
    let most = kind.a["max"].as_f64();
    match kind.t.as_str() {
        "optional" => if v.is_null() { Ok(()) } else { valid(&kind_of(&kind.a)?, v, members) },
        "text" => {
            let text = v.as_str().ok_or("Expected text.")?;
            if text.chars().count() > most.map_or(2000, |m| m as usize).min(20_000) { return Err("That text is too long.".into()) }
            Ok(())
        }
        "number" | "moment" => {
            if let Some(sides) = v["chance"].as_u64() {
                if !(1..=1_000_000_000).contains(&sides) { return Err("roll() takes 1 to 1,000,000,000.".into()) }
                *v = (crate::random(sides) + 1).into();
            }
            let n = v.as_f64().ok_or("Expected a number.")?;
            if least.is_some_and(|l| n < l) || most.is_some_and(|m| n > m) { return Err(format!("{n} is outside the allowed range.")) }
            Ok(())
        }
        "yesNo" => v.as_bool().map(|_| ()).ok_or_else(|| "Expected yes or no.".into()),
        "choice" => kind.a.as_array().is_some_and(|c| c.contains(v)).then_some(()).ok_or_else(|| "That isn't one of the choices.".into()),
        "member" => {
            if let Some(id) = v.get("id") { *v = id.clone() }
            if v.is_null() { return Ok(()) } // nobody yet
            let id = v.as_str().ok_or("Expected a member.")?;
            if !members.is_empty() && !members.contains(&id) { return Err("That member isn't here.".into()) }
            Ok(())
        }
        "members" => {
            let all = v.as_array_mut().ok_or("Expected members.")?;
            if all.len() > 500 { return Err("Too many members.".into()) }
            let one = Kind { t: "member".into(), a: Value::Null, b: Value::Null };
            all.iter_mut().try_for_each(|m| valid(&one, m, members))
        }
        "ink" => {
            let points = v.as_array().ok_or("Expected points.")?;
            let ok = points.len() <= 2000 && points.iter().all(|p| p.as_array().is_some_and(|p| p.len() == 2 && p.iter().all(Value::is_number)));
            ok.then_some(()).ok_or_else(|| "Those points can't be kept.".into())
        }
        "many" => {
            let shape = kind.a.as_object().ok_or("Unknown value.")?;
            let rows = v.as_array_mut().ok_or("Expected rows.")?;
            if rows.len() > kind.b["max"].as_u64().unwrap_or(100) as usize { return Err("Too many rows.".into()) }
            rows.iter_mut().try_for_each(|r| fits(shape, r, members))
        }
        _ => Err("Unknown value.".into()),
    }
}
pub fn fits(shape: &Map<String, Value>, v: &mut Value, members: &[&str]) -> Result<(), String> {
    let item = v.as_object_mut().ok_or("Expected an item.")?;
    if let Some(extra) = item.keys().find(|k| !shape.contains_key(*k)) { return Err(format!("“{extra}” isn't part of this.")) }
    for (field, kind) in shape {
        let kind = kind_of(kind)?;
        let slot = item.entry(field.clone()).or_insert(Value::Null);
        if slot.is_null() && kind.t == "optional" { continue }
        valid(&kind, slot, members).map_err(|e| format!("{field}: {e}"))?;
    }
    Ok(())
}
/// Turns kept ids back into people.
pub fn show(kind: &Value, v: &Value, person: &dyn Fn(&str) -> Value) -> Value {
    match kind["t"].as_str().unwrap_or("") {
        "member" => v.as_str().map_or(Value::Null, person),
        "members" => v.as_array().into_iter().flatten().filter_map(Value::as_str).map(person).collect(),
        "optional" => if v.is_null() { Value::Null } else { show(&kind["a"], v, person) },
        "many" => v.as_array().into_iter().flatten().map(|row| show_item(kind["a"].as_object(), row, person)).collect(),
        _ => v.clone(),
    }
}
pub fn show_item(shape: Option<&Map<String, Value>>, v: &Value, person: &dyn Fn(&str) -> Value) -> Value {
    let mut out = Map::new();
    for (field, kind) in shape.into_iter().flatten() {
        let shown = show(kind, &v[field], person);
        if !shown.is_null() || kind["t"] == "member" { out.insert(field.clone(), shown); }
    }
    Value::Object(out)
}
