//! The values in an entry: what a member sent, checked and written one way.

use std::fmt::Write as _;

use serde_json::{Map, Number, Value};
use ss_core::Id;

use super::{
    rounds,
    rules::{Field, Fields, Kind, MAX_ROWS},
};

/// The largest number an app can count on: past it, not every whole number
/// exists in JavaScript.
pub(crate) const MAX_NUMBER: f64 = 9_007_199_254_740_991.0;
/// Longest entry, in bytes as it is saved.
pub(crate) const MAX_ITEM: usize = 16 * 1024;

/// Something an entry points at.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Points<'a> {
    Person(Id),
    Entry(&'a str, Id),
}

/// A new entry. Every field is there afterwards, and nothing else is.
pub(crate) fn new(fields: &Fields, sent: Map<String, Value>) -> Result<Map<String, Value>, String> {
    let mut sent = known(fields, sent)?;
    fields
        .iter()
        .map(|(name, field)| Ok((name.clone(), clean(field, sent.remove(name))?)))
        .collect()
}

/// The fields someone changes, checked.
pub(crate) fn some(
    fields: &Fields,
    sent: Map<String, Value>,
) -> Result<Map<String, Value>, String> {
    known(fields, sent)?
        .into_iter()
        .map(|(name, value)| {
            let value = clean(&fields[&name], Some(value))?;
            Ok((name, value))
        })
        .collect()
}

fn known(fields: &Fields, sent: Map<String, Value>) -> Result<Map<String, Value>, String> {
    match sent.keys().find(|name| !fields.contains_key(*name)) {
        // The name is the sender's own words, so keep it short.
        Some(name) => Err(format!(
            "there is no field called {}",
            name.chars().take(40).collect::<String>()
        )),
        None => Ok(sent),
    }
}

/// One value as it is saved. The error starts with the field's label.
pub(crate) fn clean(field: &Field, value: Option<Value>) -> Result<Value, String> {
    let wrong = |what: &str| format!("{}: {what}", field.label);
    let value = match value {
        Some(Value::String(text)) => Value::String(tidy(
            &text,
            matches!(field.kind, Kind::Text { lines: true, .. }),
        )),
        value => value.unwrap_or(Value::Null),
    };
    let empty = match &value {
        Value::Null => true,
        Value::String(text) => text.is_empty(),
        Value::Array(rows) => rows.is_empty(),
        _ => false,
    };
    if empty {
        return match &field.starts {
            Some(starts) => Ok(starts.clone()),
            None if field.optional => Ok(Value::Null),
            None => Err(wrong("must be filled in")),
        };
    }
    match (&field.kind, value) {
        (Kind::Text { max, .. }, Value::String(text)) => {
            if text.chars().count() > *max {
                return Err(wrong(&format!("can have at most {max} characters")));
            }
            Ok(Value::String(text))
        }
        (Kind::Text { .. }, _) => Err(wrong("must be a text")),
        (Kind::Number { min, max, decimals }, value) => {
            number(&value, *min, *max, *decimals).map_err(|what| wrong(&what))
        }
        (Kind::Yes, value @ Value::Bool(_)) => Ok(value),
        (Kind::Yes, _) => Err(wrong("must be on or off")),
        (Kind::Pick(choices), Value::String(text)) if choices.contains(&text) => {
            Ok(Value::String(text))
        }
        (Kind::Pick(_), _) => Err(wrong("must be one of the choices")),
        (Kind::Day, Value::String(text)) if rounds::date(&text).is_some() => {
            Ok(Value::String(text))
        }
        (Kind::Day, _) => Err(wrong("must be a date")),
        (Kind::Person | Kind::Entry(_), value) => value
            .as_str()
            .and_then(|text| text.parse::<Id>().ok())
            .map(|id| Value::String(id.to_string()))
            .ok_or_else(|| wrong("isn't there")),
        (Kind::Rows { of, count, once }, Value::Array(rows)) => {
            let rows =
                self::rows(of, rows, *count, once.as_deref()).map_err(|what| wrong(&what))?;
            Ok(Value::Array(rows))
        }
        (Kind::Rows { .. }, _) => Err(wrong("must be a list of rows")),
    }
}

/// Trimmed, in one Unicode form, and without control characters. Without
/// `lines`, a line break becomes a space.
fn tidy(text: &str, lines: bool) -> String {
    let text = crate::text::nfc(text.trim());
    let mut tidy = String::with_capacity(text.len());
    for (index, line) in text.lines().enumerate() {
        if index > 0 {
            tidy.push(if lines { '\n' } else { ' ' });
        }
        let line = if lines { line } else { line.trim() };
        tidy.extend(
            line.chars()
                .map(|char| if char == '\t' { ' ' } else { char })
                .filter(|char| !char.is_control()),
        );
    }
    tidy.trim().to_owned()
}

fn number(
    value: &Value,
    min: Option<f64>,
    max: Option<f64>,
    decimals: usize,
) -> Result<Value, String> {
    let number = value
        .as_f64()
        .filter(|number| number.abs() <= MAX_NUMBER)
        .ok_or("must be a number")?;
    if min.is_some_and(|min| number < min) || max.is_some_and(|max| number > max) {
        let mut says = String::from("must be");
        let _ = match (min, max) {
            (Some(min), Some(max)) => write!(says, " from {min} to {max}"),
            (Some(min), None) => write!(says, " {min} or more"),
            (_, max) => write!(says, " {} or less", max.unwrap_or(MAX_NUMBER)),
        };
        return Err(says);
    }
    let rounded: f64 = format!("{number:.decimals$}").parse().unwrap_or(f64::NAN);
    #[expect(clippy::float_cmp, reason = "the same digits give the same number")]
    if rounded != number {
        return Err(if decimals == 0 {
            "must be a whole number".into()
        } else {
            format!("can have at most {decimals} decimals")
        });
    }
    // One way to write each number, so `5` and `5.0` are the same entry.
    #[expect(clippy::cast_possible_truncation, reason = "whole and within 2^53")]
    let written = if number.fract() == 0.0 {
        Some(Number::from(number as i64))
    } else {
        Number::from_f64(number)
    };
    written
        .map(Value::Number)
        .ok_or_else(|| "must be a number".into())
}

fn rows(
    of: &Fields,
    rows: Vec<Value>,
    count: Option<usize>,
    once: Option<&str>,
) -> Result<Vec<Value>, String> {
    if let Some(count) = count
        && rows.len() != count
    {
        return Err(format!("needs exactly {count}"));
    }
    if rows.len() > MAX_ROWS {
        return Err(format!("can have at most {MAX_ROWS}"));
    }
    let mut cleaned: Vec<Value> = Vec::with_capacity(rows.len());
    for (index, row) in rows.into_iter().enumerate() {
        let Value::Object(row) = row else {
            return Err("must be a list of rows".into());
        };
        let row = new(of, row).map_err(|what| format!("{}: {what}", index + 1))?;
        if let Some(once) = once
            && !row[once].is_null()
            && cleaned.iter().any(|other| other[once] == row[once])
        {
            return Err(format!("{} is there twice", of[once].label));
        }
        cleaned.push(Value::Object(row));
    }
    Ok(cleaned)
}

/// What `item` points at, with each field's label.
pub(crate) fn pointers<'a>(
    fields: &'a Fields,
    item: &Map<String, Value>,
) -> Vec<(&'a str, Points<'a>)> {
    let mut found = Vec::new();
    for (name, field) in fields {
        let Some(value) = item.get(name) else {
            continue;
        };
        match &field.kind {
            Kind::Rows { of, .. } => {
                for row in value.as_array().into_iter().flatten() {
                    if let Value::Object(row) = row {
                        found.extend(pointers(of, row));
                    }
                }
            }
            kind => {
                let id = value.as_str().and_then(|text| text.parse().ok());
                match (kind, id) {
                    (Kind::Person, Some(id)) => found.push((&field.label, Points::Person(id))),
                    (Kind::Entry(list), Some(id)) => {
                        found.push((&field.label, Points::Entry(list, id)));
                    }
                    _ => {}
                }
            }
        }
    }
    found
}

/// Empties every field that points at entry `id`. Whether any did.
pub(crate) fn forget(fields: &Fields, item: &mut Map<String, Value>, id: &str) -> bool {
    let mut changed = false;
    for (name, field) in fields {
        let Some(value) = item.get_mut(name) else {
            continue;
        };
        match &field.kind {
            Kind::Rows { of, .. } => {
                for row in value.as_array_mut().into_iter().flatten() {
                    if let Value::Object(row) = row {
                        changed |= forget(of, row, id);
                    }
                }
            }
            Kind::Entry(_) if value.as_str() == Some(id) => {
                *value = Value::Null;
                changed = true;
            }
            _ => {}
        }
    }
    changed
}

/// Whether some of `fields` can point at an entry.
pub(crate) fn has_entries(fields: &Fields) -> bool {
    fields.values().any(|field| match &field.kind {
        Kind::Rows { of, .. } => has_entries(of),
        Kind::Entry(_) => true,
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use super::{Points, forget, new, pointers, some};
    use crate::apps::rules::{self, Fields};
    use serde_json::{Map, Value, json};
    use ss_core::Id;

    fn fields(list: &Value) -> Fields {
        let rules = json!({ "format": 1, "name": "Test", "data": {
            "films": { "list": { "title": { "text": "Title" } }, "see": "everyone" },
            "things": { "list": list, "see": "everyone" },
        } });
        let mut rules = rules::parse(&rules.to_string()).unwrap();
        rules.lists.remove("things").unwrap().fields
    }

    fn object(value: Value) -> Map<String, Value> {
        match value {
            Value::Object(map) => map,
            other => panic!("not an object: {other}"),
        }
    }

    fn one(field: &Value, value: &Value) -> Result<Value, String> {
        let fields = fields(&json!({ "it": field }));
        new(&fields, object(json!({ "it": value }))).map(|mut item| item.remove("it").unwrap())
    }

    #[test]
    fn each_kind_takes_what_fits_and_nothing_else() {
        for (field, fits, wrong) in [
            (
                json!({ "text": "It", "max": 4 }),
                vec![
                    (json!("  a\r\n b "), json!("a b")),
                    (json!("ærøå"), json!("ærøå")),
                ],
                vec![json!("fiver"), json!(4), json!("  "), Value::Null],
            ),
            (
                json!({ "text": "It", "lines": true }),
                vec![(json!("a\r\nb\u{0}"), json!("a\nb"))],
                vec![],
            ),
            (
                json!({ "number": "It", "min": 0, "max": 10 }),
                vec![(json!(5.0), json!(5)), (json!(-0.0), json!(0))],
                vec![json!(-1), json!(11), json!(1.5), json!("5"), json!(1e300)],
            ),
            (
                json!({ "number": "It", "decimals": 2 }),
                vec![(json!(1.15), json!(1.15)), (json!(1.10), json!(1.1))],
                vec![json!(1.155)],
            ),
            (
                json!({ "yes": "It" }),
                vec![(json!(false), json!(false))],
                vec![json!("true"), json!(1)],
            ),
            (
                json!({ "pick": "It", "choices": ["Small", "Large"] }),
                vec![(json!("Large"), json!("Large"))],
                vec![json!("large"), json!(1)],
            ),
            (
                json!({ "day": "It" }),
                vec![(json!("2026-12-29"), json!("2026-12-29"))],
                vec![json!("2026-02-30"), json!("tomorrow")],
            ),
            (
                json!({ "rows": "It", "count": 2, "once": "a", "of": { "a": { "number": "A" } } }),
                vec![(
                    json!([{ "a": 1 }, { "a": 2.0 }]),
                    json!([{ "a": 1 }, { "a": 2 }]),
                )],
                vec![
                    json!([{ "a": 1 }]),
                    json!([{ "a": 1 }, { "a": 1.0 }]),
                    json!([{ "a": 1 }, { "b": 1 }]),
                    json!([1, 2]),
                ],
            ),
        ] {
            for (sent, saved) in fits {
                assert_eq!(one(&field, &sent), Ok(saved));
            }
            for sent in wrong {
                let answer = one(&field, &sent);
                assert!(
                    answer
                        .as_ref()
                        .is_err_and(|error| error.starts_with("It: ")),
                    "{field} {sent}: {answer:?}"
                );
            }
        }
    }

    #[test]
    fn what_is_left_out_is_empty_or_starts_with_its_value() {
        let fields = fields(&json!({
            "note": { "text": "Note", "optional": true },
            "done": { "yes": "Done", "starts": false },
        }));
        assert_eq!(
            Value::Object(new(&fields, Map::new()).unwrap()),
            json!({ "note": null, "done": false })
        );
        assert_eq!(
            Value::Object(some(&fields, object(json!({ "note": "" }))).unwrap()),
            json!({ "note": null })
        );
        assert!(some(&fields, object(json!({ "by": "me" }))).is_err());
    }

    #[test]
    fn pointers_are_found_and_forgotten_also_in_rows() {
        let fields = fields(&json!({
            "who": { "person": "Who" },
            "film": { "entry": "Film", "list": "films" },
            "also": { "rows": "Also", "of": { "film": { "entry": "Film", "list": "films" } } },
        }));
        let (person, film) = (Id::generate(), Id::generate());
        let text = film.to_string();
        // Ids are read in either case and saved in one.
        let mut item = new(
            &fields,
            object(json!({
                "who": person.to_string(), "film": text.to_lowercase(), "also": [{ "film": text }],
            })),
        )
        .unwrap();
        assert_eq!(
            pointers(&fields, &item),
            [
                ("Film", Points::Entry("films", film)),
                ("Film", Points::Entry("films", film)),
                ("Who", Points::Person(person)),
            ]
        );
        assert!(!forget(&fields, &mut item, &person.to_string()));
        assert!(forget(&fields, &mut item, &text));
        assert_eq!(
            Value::Object(item),
            json!({ "who": person.to_string(), "film": null, "also": [{ "film": null }] })
        );
    }
}
