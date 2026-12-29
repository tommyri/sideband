//! RSS and Atom feeds.
//!
//! Only what a feed says about itself is used. The reader stops after a few
//! items, which are looked at to tell a podcast from other feeds. Nothing in a
//! feed is requested, except its picture for a thumbnail. Entities a feed
//! declares are dropped and never expanded.
//!
//! The address of a private feed is a key to it, so a value from the feed that
//! repeats a part of the address that could be one is left out.

use quick_xml::{
    Reader,
    events::{BytesStart, Event},
};
use reqwest::{
    Url,
    header::{CONTENT_TYPE, HeaderMap},
};

use super::{
    parse::{Card, TEXT_CHARS, TITLE_CHARS, absolute},
    text::{clip, decode, visible},
};

const NAME_CHARS: usize = 100;
/// Items to look at, and limits for one feed.
const MAX_ITEMS: usize = 3;
const MAX_EVENTS: usize = 20_000;
const MAX_DEPTH: usize = 24;
const MAX_ATTRIBUTES: usize = 24;
/// Bytes kept of one value.
const MAX_VALUE: usize = 4096;

/// Whether a response says that it is a feed.
pub(super) fn declared(headers: &HeaderMap) -> bool {
    headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .is_some_and(|mime| {
            matches!(
                mime.trim().to_ascii_lowercase().as_str(),
                "application/rss+xml" | "application/atom+xml" | "application/rdf+xml"
            )
        })
}

/// What a feed says about itself.
#[derive(Default)]
struct Feed {
    title: Option<String>,
    about: Option<String>,
    subtitle: Option<String>,
    author: Option<String>,
    cover: Option<String>,
    picture: Option<String>,
    podcast: bool,
    /// It asks not to be listed, as private podcasts do.
    unlisted: bool,
}

/// The card for a feed, or `None` when `body` is something else. A feed
/// without a title gives a card without one, which is never shown.
pub(crate) fn read(body: &str, page: &Url, shared: &Url) -> Option<Card> {
    let start = body.trim_start_matches(['\u{feff}', ' ', '\t', '\r', '\n']);
    let xml = ["<?xml", "<!--", "<rss", "<feed", "<rdf:RDF", "<atom:feed"]
        .iter()
        .any(|open| start.starts_with(open));
    if !xml {
        return None;
    }
    let feed = scan(start)?;
    let keys = Keys::of([shared, page]);
    let words = |text: Option<String>, max| clip(text.map(|text| visible(&decode(&text))), max);
    let picture = |raw: &Option<String>| {
        absolute(page, raw.as_deref()).filter(|address| !keys.may_show(address))
    };
    let mut pictures = [&feed.cover, &feed.picture].into_iter().filter_map(picture);
    let title = words(feed.title, TITLE_CHARS).filter(|title| !keys.shows(title));
    let mut card = Card {
        description: words(feed.about.or(feed.subtitle), TEXT_CHARS)
            // Some name the subscriber here.
            .filter(|text| !feed.unlisted && !keys.may_show(text)),
        image: pictures.next(),
        ..Card::default()
    };
    card.alternates.extend(pictures);
    card.details.kind = Some(if feed.podcast { "show" } else { "feed" }.into());
    card.details.author = words(feed.author, NAME_CHARS)
        .filter(|name| !name.contains('@') && !keys.may_show(name) && title.as_ref() != Some(name));
    card.title = title;
    Some(card)
}

fn scan(xml: &str) -> Option<Feed> {
    let mut reader = Reader::from_str(xml);
    let config = reader.config_mut();
    // Real feeds have all of these mistakes.
    config.check_end_names = false;
    config.allow_unmatched_ends = true;
    config.allow_dangling_amp = true;
    let mut feed = Feed::default();
    let mut path: Vec<String> = Vec::new();
    let mut value = String::new();
    let mut root = String::new();
    let mut items = 0;
    for _ in 0..MAX_EVENTS {
        // A feed longer than the limit ends in the middle of something.
        let Ok(event) = reader.read_event() else {
            break;
        };
        match event {
            Event::Start(tag) => {
                let name = tag.name().as_ref().to_owned();
                if path.is_empty() {
                    name.split_once(':')
                        .map_or("", |(prefix, _)| prefix)
                        .clone_into(&mut root);
                    if !matches!(local(&name), "rss" | "feed" | "RDF") {
                        return None;
                    }
                }
                let name = plain(name, &root);
                feed.tag(&path, &name, &tag);
                path.push(name);
                value.clear();
                if path.len() > MAX_DEPTH {
                    break;
                }
            }
            Event::Empty(tag) if !path.is_empty() => {
                let name = plain(tag.name().as_ref().to_owned(), &root);
                feed.tag(&path, &name, &tag);
            }
            Event::End(_) => {
                feed.value(&path, &mut value);
                if matches!(path.last().map(String::as_str), Some("item" | "entry")) {
                    items += 1;
                    if items == MAX_ITEMS {
                        break;
                    }
                }
                path.pop();
                value.clear();
                if path.is_empty() {
                    break;
                }
            }
            Event::Text(text) => add(&mut value, text.as_ref()),
            Event::CData(text) => add(&mut value, text.as_ref()),
            Event::GeneralRef(name) => {
                let raw = format!("&{};", name.as_ref());
                let text = decode(&raw);
                // Unknown names are the feed's own, which are never expanded.
                if text != raw {
                    add(&mut value, &text);
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    (!root.is_empty() || !path.is_empty() || feed.title.is_some()).then_some(feed)
}

fn local(name: &str) -> &str {
    name.split_once(':').map_or(name, |(_, local)| local)
}

/// `atom:title` in an `atom:feed` is `title`.
fn plain(name: String, root: &str) -> String {
    match name.split_once(':') {
        Some((prefix, local)) if prefix == root => local.to_owned(),
        _ => name,
    }
}

fn add(value: &mut String, text: &str) {
    let room = MAX_VALUE.saturating_sub(value.len());
    let end = text.floor_char_boundary(room);
    value.push_str(text.get(..end).unwrap_or_default());
}

fn attribute(tag: &BytesStart<'_>, name: &str) -> Option<String> {
    tag.attributes()
        .with_checks(false)
        .take(MAX_ATTRIBUTES)
        .flatten()
        .find(|found| found.key.as_ref() == name)
        .map(|found| decode(&found.value))
}

/// Where in a feed something is, without the parts around it.
fn place(path: &[String]) -> Option<Vec<&str>> {
    let mut parts = path.iter().map(String::as_str);
    match parts.next()? {
        "rss" | "RDF" => (parts.next()? == "channel").then(|| parts.collect()),
        "feed" => Some(parts.collect()),
        _ => None,
    }
}

impl Feed {
    fn tag(&mut self, path: &[String], name: &str, tag: &BytesStart<'_>) {
        let Some(place) = place(path) else { return };
        match (place.as_slice(), name) {
            ([], "itunes:image") => self.cover = attribute(tag, "href"),
            ([], "itunes:category") => self.podcast = true,
            (["item"], "enclosure") | (["entry"], "link") => {
                self.podcast |= attribute(tag, "type").is_some_and(|kind| {
                    kind.starts_with("audio/")
                        || (name == "enclosure" && kind.starts_with("video/"))
                });
            }
            _ => {}
        }
    }

    fn value(&mut self, path: &[String], value: &mut String) {
        let Some(place) = place(path) else { return };
        let slot = match place.as_slice() {
            ["title"] => &mut self.title,
            ["description" | "itunes:summary"] => &mut self.about,
            ["subtitle" | "itunes:subtitle"] => &mut self.subtitle,
            ["itunes:author" | "dc:creator"] | ["author", "name"] => &mut self.author,
            ["image", "url"] | ["logo"] => &mut self.picture,
            ["itunes:block" | "googleplay:block"] => {
                self.unlisted |= value.trim().eq_ignore_ascii_case("yes");
                return;
            }
            _ => return,
        };
        if slot.is_none() && !value.trim().is_empty() {
            *slot = Some(std::mem::take(value));
        }
    }
}

/// The parts of a feed's address that could open it.
struct Keys {
    /// Hardly anything but a key.
    clear: Vec<String>,
    /// Could be one, or a name such as `Radio538`.
    likely: Vec<String>,
}

impl Keys {
    fn of(urls: [&Url; 2]) -> Self {
        let mut keys = Self {
            clear: Vec::new(),
            likely: Vec::new(),
        };
        for url in urls {
            for part in url.path_segments().into_iter().flatten() {
                keys.add("", part);
                keys.add("", part.split('.').next().unwrap_or_default());
            }
            for (name, value) in url.query_pairs() {
                keys.add(&name.to_lowercase(), &value);
            }
            for pair in url.query().unwrap_or_default().split('&') {
                // As it is written in the address too.
                keys.add("", pair.split_once('=').map_or(pair, |(_, value)| value));
            }
        }
        keys
    }

    fn add(&mut self, name: &str, value: &str) {
        const NAMES: [&str; 8] = [
            "auth", "key", "token", "secret", "sig", "pass", "user", "email",
        ];
        let digit = value.bytes().any(|b| b.is_ascii_digit());
        let mixed = value
            .as_bytes()
            .windows(2)
            .any(|pair| matches!(pair, [a, b] if a.is_ascii_lowercase() && b.is_ascii_uppercase()));
        let random = digit || mixed;
        let named = value.len() >= 4 && NAMES.iter().any(|part| name.contains(part));
        if named || (value.len() >= 16 && random) || value.len() >= 32 {
            self.clear.push(value.to_lowercase());
        } else if value.len() >= 6 && random {
            self.likely.push(value.to_lowercase());
        }
    }

    fn shows(&self, text: &str) -> bool {
        let text = text.to_lowercase();
        self.clear.iter().any(|key| text.contains(key))
    }

    fn may_show(&self, text: &str) -> bool {
        let lower = text.to_lowercase();
        self.shows(text) || self.likely.iter().any(|key| lower.contains(key))
    }
}

#[cfg(test)]
#[path = "feeds_tests.rs"]
mod tests;
