//! Calendar events.
//!
//! Event sites describe theirs in structured data. A public Google Calendar
//! event has the same fields in its markup, and a link that adds an event to
//! a calendar has them in the address.
//!
//! Opening some calendar links answers an invitation, and others are somebody's
//! private calendar. [`private`] keeps the server from requesting either.

use reqwest::Url;

use super::{
    maps::param,
    parse::{self, Card, TITLE_CHARS},
    text::{clip, visible},
};

const PLACE_CHARS: usize = 60;

/// Whether requesting `url` could answer an invitation or read a calendar
/// that was shared with one person. Redirects are checked too.
pub(super) fn private(url: &Url) -> bool {
    let host = url.host_str().unwrap_or_default();
    let path = url.path().to_ascii_lowercase();
    if path
        .rsplit_once('.')
        .is_some_and(|(_, ending)| ending == "ics")
        || path.contains("/owa/calendar/")
        || host.ends_with("caldav.icloud.com")
    {
        return true;
    }
    is_google(url)
        && (path.contains("/ical/")
            || url.query_pairs().any(|(key, value)| {
                // `tok` lets anyone who has it see and answer the invitation.
                matches!(&*key, "tok" | "rst")
                    || (key == "action" && value.eq_ignore_ascii_case("respond"))
            }))
}

fn is_google(url: &Url) -> bool {
    match url.host_str() {
        Some("calendar.google.com") => true,
        Some("www.google.com" | "google.com") => url.path().starts_with("/calendar/"),
        _ => false,
    }
}

/// The event in a link that adds it to a calendar. The page behind it only
/// asks the visitor to sign in, so it is not requested.
pub(super) fn offered(url: &Url) -> Option<Card> {
    if !is_google(url) || param(url, &["action"])? != "TEMPLATE" {
        return None;
    }
    let mut card = Card {
        title: Some(clip(param(url, &["text"]), TITLE_CHARS)?),
        ..Card::default()
    };
    let details = &mut card.details;
    details.kind = Some("event".into());
    details.starts =
        param(url, &["dates"]).and_then(|dates| written(dates.split('/').next().unwrap_or("")));
    details.facts = clip(param(url, &["location"]), PLACE_CHARS)
        .into_iter()
        .collect();
    // Without an offset the time is in the zone the link names.
    if details
        .starts
        .as_deref()
        .is_some_and(|time| time.contains('T') && !time.ends_with('Z'))
        && let Some(zone) = param(url, &["ctz"])
        && let Some((_, city)) = zone.rsplit_once('/')
    {
        let city = city.replace('_', " ");
        details
            .facts
            .extend(clip(Some(format!("{city} time")), PLACE_CHARS));
    }
    Some(card)
}

/// Reads a public Google Calendar event. Its page also has the numbers and
/// codes to join by, which are left out.
pub(super) fn apply(card: &mut Card, url: &Url, body: &str) {
    if !is_google(url) || !url.path().ends_with("/event") {
        return;
    }
    let mut start = None;
    let mut place = None;
    for tag in parse::tags(body) {
        match tag.attr("itemprop") {
            Some("startDate") if start.is_none() => start = tag.attr("datetime").and_then(written),
            Some("location") if place.is_none() => {
                let words = tag.attr("content").map(str::to_owned).or_else(|| {
                    let end = tag
                        .rest
                        .find("</td>")
                        .or_else(|| tag.rest.find("</span>"))?;
                    // "(map)" follows the place, as a link.
                    let text = tag.rest.get(..end)?.split("<a ").next()?;
                    Some(visible(text).trim().trim_end_matches('(').to_owned())
                });
                place = clip(words, PLACE_CHARS);
            }
            _ => {}
        }
    }
    let Some(start) = start else { return };
    card.details.kind = Some("event".into());
    card.details.starts = Some(start);
    card.details.facts = place.into_iter().collect();
    card.description = card.description.take().map(|text| without_queries(&text));
}

/// `20270206T190000Z` or `20270206` with its separators.
fn written(value: &str) -> Option<String> {
    let (day, time) = value.split_once('T').unwrap_or((value, ""));
    let (time, zone) = time
        .strip_suffix('Z')
        .map_or((time, ""), |time| (time, "Z"));
    let digits = |s: &str, n: usize| s.len() == n && s.bytes().all(|c| c.is_ascii_digit());
    if !digits(day, 8) || !(time.is_empty() || digits(time, 6)) {
        return None;
    }
    let part = |s: &str, at: usize| s.get(at..at + 2).unwrap_or_default().to_owned();
    let day = format!("{}-{}-{}", day.get(..4)?, part(day, 4), part(day, 6));
    if time.is_empty() {
        return Some(day);
    }
    let (hour, minute, second) = (part(time, 0), part(time, 2), part(time, 4));
    Some(format!("{day}T{hour}:{minute}:{second}{zone}"))
}

/// An address in a description can have the password of a meeting in it.
fn without_queries(text: &str) -> String {
    text.split(' ')
        .map(|word| match word.split_once('?') {
            Some((address, _)) if address.contains("://") => address,
            _ => word,
        })
        .collect::<Vec<_>>()
        .join(" ")
}
