//! Apple Maps places, routes and searches.
//!
//! A page names its place, but calls every route "Apple Maps". Its picture is
//! a signed map with a mark on the place. A search without a position shows
//! the area around the server that asked, so a map is kept only when it has a
//! mark or lies where the link itself points.

use reqwest::Url;
use serde_json::Value;

use super::{
    maps::{param, point, route, written},
    parse::Card,
};

/// How far a mark can be from the point in the address, in degrees.
const NEAR: f64 = 0.001;

pub(super) fn apply(card: &mut Card, url: &Url) {
    let ends = |names: &[&str]| param(url, names).map(|end| point(&end).map_or(end, written));
    let destination = ends(&["destination", "daddr"]);
    let given = [
        "ll",
        "coordinate",
        "center",
        "near",
        "sll",
        "q",
        "destination",
        "daddr",
        "source",
        "saddr",
    ]
    .iter()
    .filter_map(|name| point(&param(url, &[name])?))
    .collect::<Vec<_>>();
    let relevant = |image: &String| {
        Url::parse(image)
            .ok()
            .and_then(|image| Snapshot::read(&image))
            .is_some_and(|map| map.shows(&given))
    };
    card.image = card.image.take().filter(relevant);
    card.alternates.retain(relevant);

    if let Some(end) = destination {
        // The page only says which town or address the route ends at.
        let nearby = card
            .description
            .take()
            .filter(|_| param(url, &["destination", "daddr"]).is_some_and(|s| point(&s).is_some()));
        card.title = Some(route(ends(&["source", "saddr"]), &end));
        card.description = travel_mode(url).map(str::to_owned).or(nearby);
        card.details.kind = Some("directions".into());
        return;
    }
    let search = param(url, &["query", "q"]);
    let title = card.title.take();
    let title = title.map(|title| title.trim_start_matches('🔎').trim().to_owned());
    card.title = title
        .filter(|title| !title.is_empty() && title != "Apple Maps")
        .or_else(|| search.map(|text| point(&text).map_or(text, written)))
        .or_else(|| param(url, &["name"]))
        .or_else(|| given.first().copied().map(written));
    // The rest of the page's own words are the same for every place.
    let town = card.description.take().and_then(|text| {
        let (place, _) = text.split_once(" on Apple Maps.")?;
        let about = place.strip_prefix("View details about ")?;
        let name = card.title.as_deref()?;
        let town = about.strip_prefix(name)?.strip_prefix(" in ")?;
        Some(town.to_owned())
    });
    card.description = param(url, &["address"])
        .or(town)
        .or_else(|| given.first().copied().map(written))
        .filter(|text| card.title.as_ref() != Some(text));
}

fn travel_mode(url: &Url) -> Option<&'static str> {
    match param(url, &["mode", "dirflg"])?.as_str() {
        "walking" | "w" => Some("Walking directions"),
        "driving" | "d" => Some("Driving directions"),
        "cycling" | "c" => Some("Cycling directions"),
        "transit" | "r" => Some("Transit directions"),
        _ => None,
    }
}

/// The picture on a page.
struct Snapshot {
    /// The middle, unless the marks decide it, and half its height and width.
    view: Option<((f64, f64), (f64, f64))>,
    marks: Vec<(f64, f64)>,
}

impl Snapshot {
    fn read(image: &Url) -> Option<Self> {
        if image.host_str() != Some("snapshot.apple-mapkit.com")
            || image.path() != "/api/v1/snapshot"
        {
            return None;
        }
        let marks = param_whole(image, "annotations")
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|marks| {
                let marks = marks.as_array()?.iter();
                Some(
                    marks
                        .filter_map(|mark| point(mark.get("point")?.as_str()?))
                        .collect(),
                )
            })
            .unwrap_or_default();
        let view = param(image, &["center"])
            .and_then(|text| point(&text))
            .and_then(|center| {
                let (height, width) = point(&param(image, &["spn", "span"])?)?;
                Some((center, (height / 2.0, width / 2.0)))
            });
        Some(Self { view, marks })
    }

    fn shows(&self, given: &[(f64, f64)]) -> bool {
        let within = |a: (f64, f64), b: (f64, f64), size: (f64, f64)| {
            (a.0 - b.0).abs() <= size.0 && (a.1 - b.1).abs() <= size.1
        };
        if given.is_empty() {
            return !self.marks.is_empty();
        }
        given.iter().all(|place| {
            self.marks
                .iter()
                .any(|mark| within(*place, *mark, (NEAR, NEAR)))
                || self
                    .view
                    .is_some_and(|(center, size)| within(*place, center, size))
        })
    }
}

/// A value of any length, unlike a label.
fn param_whole(url: &Url, name: &str) -> Option<String> {
    let (_, value) = url.query_pairs().find(|(key, _)| key == name)?;
    Some(value.into_owned())
}
