//! OpenStreetMap places, pins, routes and searches.
//!
//! Every page has the same words and the site's logo. There is no picture of
//! a place, and tiles are not meant for this. A view shared as `#map=` never
//! gets here, because links are fetched and stored without their fragment.
//! It is only known when a short link redirects to one.

use reqwest::Url;

use super::{
    maps::{param, point, route, written},
    parse::Card,
};

pub(super) fn apply(card: &mut Card, url: &Url, body: &str) {
    let mut path = url.path_segments().into_iter().flatten();
    let kind = path.next().unwrap_or_default();
    let id = path.next().unwrap_or_default();
    let pin = param(url, &["mlat"])
        .zip(param(url, &["mlon"]))
        .and_then(|(lat, lng)| point(&format!("{lat},{lng}")));
    // Always the logo.
    card.image = None;
    card.alternates.clear();
    if kind.is_empty() && pin.is_none() && view(url).is_none() {
        // The front page is about the site itself.
        return;
    }
    card.description = None;
    // Such a page has not found out what it shows yet.
    card.title = card.title.take().filter(|title| title != "OpenStreetMap");
    match kind {
        "node" | "way" | "relation" => {
            card.title = card.title.take().map(|title| named(&title, id));
            card.description = position(body);
        }
        "directions" => {
            let stops = param(url, &["route"]).unwrap_or_default();
            let mut stops = stops.split(';').map(|stop| point(stop).map(written));
            let start = param(url, &["from"]).or_else(|| stops.next().flatten());
            let end = param(url, &["to"]).or_else(|| stops.next_back().flatten());
            let Some(end) = end else { return };
            card.title = Some(route(start, &end));
            card.details.kind = Some("directions".into());
            card.description = param(url, &["engine"])
                .and_then(|engine| travel_mode(&engine))
                .map(str::to_owned);
        }
        "search" => card.title = card.title.take().or_else(|| param(url, &["query"])),
        "" => card.title = pin.or_else(|| view(url)).map(written),
        _ => {}
    }
}

/// "Node: London (107775)" is "London", and "Way: 28" stays "Way 28".
fn named(title: &str, id: &str) -> String {
    let Some((kind, name)) = title.split_once(": ") else {
        return title.to_owned();
    };
    let name = name.strip_suffix(&format!(" ({id})")).unwrap_or(name);
    if name == id {
        format!("{kind} {id}")
    } else {
        name.to_owned()
    }
}

/// Only a point has a position on its page.
fn position(body: &str) -> Option<String> {
    let text = |class: &str| {
        let (_, rest) = body.split_once(&format!(r#"<span class="{class}">"#))?;
        rest.split('<').next()
    };
    let (lat, lng) = (text("latitude")?, text("longitude")?);
    point(&format!("{lat},{lng}")).map(written)
}

fn view(url: &Url) -> Option<(f64, f64)> {
    let map = url.fragment()?.strip_prefix("map=")?;
    let (_, place) = map.split('&').next()?.split_once('/')?;
    point(&place.replacen('/', ",", 1))
}

fn travel_mode(engine: &str) -> Option<&'static str> {
    match engine.rsplit('_').next()? {
        "foot" => Some("Walking directions"),
        "car" => Some("Driving directions"),
        "bike" | "bicycle" => Some("Cycling directions"),
        _ => None,
    }
}
