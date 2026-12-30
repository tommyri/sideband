//! Schema.org JSON-LD.
//!
//! A page can describe several things: the article, a clip inside it, the
//! products in a sidebar, the site. Everything the page lists is collected
//! first. [`Structured::choose`] then takes the one the page is about, or
//! nothing when that is unclear. The order is documented in
//! `docs/plan/notes/link-metadata.md`.

use reqwest::Url;
use serde_json::Value;

use super::{
    games, media,
    parse::{Card, TEXT_CHARS, TITLE_CHARS, absolute},
    text::{clip, decode, same_title},
};

/// One script block, and how many things a page can describe.
const MAX_BLOCK: usize = 131_072;
const MAX_ITEMS: usize = 48;
const NAME_CHARS: usize = 100;
const FACT_CHARS: usize = 60;
const DAY: u32 = 86_400;

/// What a thing is, as far as a card cares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Family {
    Article,
    Recipe,
    Product,
    Event,
    Book,
    Film,
    Post,
    Video,
    Music,
    Podcast,
    Gallery,
    Place,
    Game,
}

impl Family {
    fn of(name: &str) -> Option<Self> {
        let name = name.rsplit(['/', '#', ':']).next()?;
        Some(match name {
            "Recipe" => Self::Recipe,
            "Product" | "ProductGroup" | "IndividualProduct" | "ProductModel" => Self::Product,
            "Book" | "Audiobook" => Self::Book,
            "Movie" | "TVSeries" | "TVSeason" | "TVEpisode" => Self::Film,
            "SocialMediaPosting" | "DiscussionForumPosting" => Self::Post,
            "VideoObject" => Self::Video,
            "MusicRecording" | "MusicComposition" | "MusicAlbum" | "MusicPlaylist"
            | "MusicGroup" => Self::Music,
            "PodcastSeries" | "PodcastSeason" | "RadioSeries" | "PodcastEpisode"
            | "RadioEpisode" => Self::Podcast,
            "ImageGallery" | "PhotoAlbum" => Self::Gallery,
            "Place" => Self::Place,
            "VideoGame" => Self::Game,
            "BlogPosting" | "LiveBlogPosting" | "Report" => Self::Article,
            "Festival" => Self::Event,
            _ if name.ends_with("Article") => Self::Article,
            _ if name.ends_with("Event") => Self::Event,
            _ => return None,
        })
    }

    /// The `kind` readers get. `media.rs` is more exact about the last ones.
    fn kind(self) -> &'static str {
        match self {
            Self::Article => "article",
            Self::Recipe => "recipe",
            Self::Product => "product",
            Self::Event => "event",
            Self::Book => "book",
            Self::Film => "movie",
            Self::Post => "socialmediaposting",
            Self::Video => "videoobject",
            Self::Music => "song",
            Self::Podcast => "episode",
            Self::Gallery => "photoalbum",
            Self::Place => "place",
            Self::Game => games::GAME,
        }
    }

    /// Often something on a page and not what the page is about.
    fn secondary(self) -> bool {
        matches!(
            self,
            Self::Video | Self::Music | Self::Podcast | Self::Gallery | Self::Place
        )
    }

    /// Says more than that the page is an article about the thing.
    fn specific(self) -> bool {
        !self.secondary() && !matches!(self, Self::Article | Self::Post)
    }
}

/// Everything a page describes, in page order.
#[derive(Default)]
pub(super) struct Structured {
    items: Vec<(Family, Value)>,
    /// Names of the people and groups that others refer to by `@id`.
    named: Vec<(String, String)>,
    /// Name and description of the account a profile page is about.
    pub(super) profile: Option<(String, Option<String>)>,
}

impl Structured {
    /// Reads one script block. A broken one is skipped.
    pub(super) fn read(&mut self, data: &str) {
        if data.len() > MAX_BLOCK {
            return;
        }
        let data = unwrapped(data);
        let value = serde_json::from_str(data).or_else(|_| {
            // Line breaks inside a string are common, and not valid JSON.
            serde_json::from_str::<Value>(&data.replace(char::is_control, " "))
        });
        if let Ok(value) = value {
            self.collect(value, 0);
        }
    }

    fn collect(&mut self, value: Value, depth: u8) {
        if depth > 3 || self.items.len() >= MAX_ITEMS {
            return;
        }
        match value {
            Value::Array(rows) => {
                for row in rows.into_iter().take(MAX_ITEMS) {
                    self.collect(row, depth + 1);
                }
            }
            Value::Object(mut row) => {
                if let Some(graph) = row.remove("@graph") {
                    self.collect(graph, depth + 1);
                }
                // `ItemPage` and `WebPage` wrap what the page is about.
                if let Some(entity) = row.remove("mainEntity") {
                    if row.get("@type").is_some_and(|kind| kind == "ProfilePage")
                        && self.profile.is_none()
                        && let Some(name) = clip(text(&entity, "name"), TITLE_CHARS)
                    {
                        let about = clip(text(&entity, "description"), TEXT_CHARS);
                        self.profile = Some((name, about));
                    }
                    self.collect(entity, depth + 1);
                }
                let row = Value::Object(row);
                if let Some(family) = family(&row)
                    && name(&row).is_some()
                {
                    self.items.push((family, row));
                } else if let Some(id) = row.get("@id").and_then(Value::as_str)
                    && let Some(name) = text(&row, "name")
                    && self.named.len() < MAX_ITEMS
                {
                    self.named.push((id.to_owned(), name));
                }
            }
            _ => {}
        }
    }

    /// The thing `page` is about. `title` is what the page calls itself and
    /// `article` whether Open Graph says it is an article.
    pub(super) fn choose(self, page: &Url, title: Option<&str>, article: bool) -> Option<Card> {
        let score = |(family, row): &(Family, Value)| {
            let mut score = 0;
            if about(row, page) {
                score += 4;
            }
            if let (Some(title), Some(name)) = (title, name(row))
                && same_title(title, &name)
            {
                score += 2;
            }
            (score > 0).then(|| score + u8::from(family.specific()))
        };
        let mut best: Option<(u8, usize)> = None;
        for (at, item) in self.items.iter().enumerate() {
            if let Some(score) = score(item)
                && best.is_none_or(|(top, _)| score > top)
            {
                best = Some((score, at));
            }
        }
        let at = if let Some((_, at)) = best {
            at
        } else {
            // A single thing can have another title than its page. One of
            // many is a guess, and so is anything on the front page.
            let main = |(family, _): &&(Family, Value)| !family.secondary();
            let single = match self.items.iter().filter(main).count() {
                0 => self.items.len() == 1 && !article,
                1 => true,
                _ => false,
            };
            if !single || page.path() == "/" {
                return None;
            }
            self.items
                .iter()
                .position(|(family, _)| !family.secondary())
                .unwrap_or(0)
        };
        let (family, row) = self.items.get(at)?;
        Some(card(*family, row, page, title, &self.named))
    }
}

/// Some sites hide the block from old browsers.
fn unwrapped(data: &str) -> &str {
    let Some((_, data)) = data.split_once("<![CDATA[") else {
        return data;
    };
    let data = data.rsplit_once("]]>").map_or(data, |(data, _)| data);
    data.trim_start()
        .trim_start_matches("*/")
        .trim_end()
        .trim_end_matches("/*")
        .trim_end_matches("//")
}

fn family(row: &Value) -> Option<Family> {
    let names = each(row.get("@type")?);
    let found = names
        .iter()
        .filter_map(|name| Family::of(name.as_str()?))
        .collect::<Vec<_>>();
    // `["Product", "Book"]` is a book for sale.
    found
        .iter()
        .find(|family| **family != Family::Product)
        .or(found.first())
        .copied()
}

pub(super) fn each(value: &Value) -> &[Value] {
    value
        .as_array()
        .map_or_else(|| std::slice::from_ref(value), Vec::as_slice)
}

/// A string, or the first one in a list.
fn text(row: &Value, name: &str) -> Option<String> {
    let value = each(row.get(name)?).first()?;
    let value = value.get("name").unwrap_or(value).as_str()?;
    Some(decode(value)).filter(|text| !text.trim().is_empty())
}

fn name(row: &Value) -> Option<String> {
    text(row, "headline").or_else(|| text(row, "name"))
}

/// Whether the thing gives `page` as its own address.
fn about(row: &Value, page: &Url) -> bool {
    let same = |value: &Value| {
        let address = value.get("@id").unwrap_or(value).as_str();
        address
            .and_then(|raw| page.join(raw).ok())
            .is_some_and(|url| {
                let plain = |url: &Url| {
                    let host = url.host_str().unwrap_or_default();
                    let host = host.strip_prefix("www.").unwrap_or(host).to_owned();
                    (host, url.path().trim_end_matches('/').to_owned())
                };
                // Without a path it is the address of the site.
                url.path() != "/" && plain(&url) == plain(page)
            })
    };
    ["url", "@id", "mainEntityOfPage"]
        .into_iter()
        .filter_map(|key| row.get(key))
        .any(same)
}

fn card(
    family: Family,
    row: &Value,
    page: &Url,
    shown: Option<&str>,
    named: &[(String, String)],
) -> Card {
    let mut card = Card {
        title: clip(name(row), TITLE_CHARS),
        description: clip(
            ["description", "articleBody", "text"]
                .into_iter()
                .find_map(|key| text(row, key)),
            TEXT_CHARS,
        ),
        ..Card::default()
    };
    let details = &mut card.details;
    details.kind = Some(family.kind().into());
    // The day a game came out is not the day its page was written.
    details.published = clip(text(row, "datePublished"), 40).filter(|_| family != Family::Game);
    details.count = row
        .get("numberOfItems")
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok());
    if !matches!(family, Family::Film | Family::Recipe | Family::Event) {
        details.duration = text(row, "duration").as_deref().and_then(duration);
    }
    let publisher = (family == Family::Game).then_some("publisher");
    let author = ["author", "byArtist", "creator", "director"]
        .into_iter()
        .chain(publisher)
        .find_map(|key| row.get(key))
        .map_or(&[][..], each);
    details.author = authors(author).or_else(|| {
        let id = author.first()?.get("@id")?.as_str()?;
        let (_, name) = named.iter().find(|(known, _)| known == id)?;
        byline(name)
    });
    if matches!(family, Family::Music | Family::Podcast | Family::Video) {
        card.work = media::work(row, name(row), details.author.clone());
    }
    if family == Family::Game {
        card.work.title.clone_from(&card.title);
        card.work.about.clone_from(&card.description);
    }
    if let Some(first) = author.first() {
        details.handle = clip(text(first, "alternateName"), NAME_CHARS);
        details.avatar = first.get("image").and_then(|image| picture(image, page));
    }
    if family == Family::Post
        && let Some(quote) = row
            .get("sharedContent")
            .filter(|quote| self::family(quote) == Some(Family::Post))
    {
        details.quote = clip(
            text(quote, "articleBody").or_else(|| text(quote, "text")),
            TEXT_CHARS,
        );
        details.quote_author = clip(text(quote, "author"), NAME_CHARS);
    }
    let mut pictures = row
        .get("thumbnailUrl")
        .or_else(|| row.get("image"))
        .map_or(&[][..], each)
        .iter()
        .take(8)
        .filter_map(|image| picture(image, page));
    card.image = pictures.next();
    if matches!(family, Family::Gallery | Family::Post) {
        details.images = pictures.take(2).collect();
    } else {
        // Each of these shows the one thing the page is about.
        card.alternates
            .extend(card.image.clone().into_iter().chain(pictures).take(2));
    }
    if family == Family::Event {
        details.starts = text(row, "startDate").filter(|date| is_date(date));
    }
    // The page and its data can each leave out a year or a brand.
    let title = [shown, card.title.as_deref()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    details.facts = facts(family, row, &title)
        .into_iter()
        .filter_map(|fact| clip(Some(fact), FACT_CHARS))
        .collect();
    card
}

fn picture(image: &Value, page: &Url) -> Option<String> {
    let image = each(image).first()?;
    let address = ["url", "contentUrl"]
        .into_iter()
        .find_map(|key| image.get(key))
        .unwrap_or(image);
    absolute(page, address.as_str())
}

/// One or two names in full, and a count for more.
pub(super) fn authors(list: &[Value]) -> Option<String> {
    let names = list
        .iter()
        .filter_map(|author| author.get("name").unwrap_or(author).as_str())
        .filter_map(|name| byline(&decode(name)))
        .collect::<Vec<_>>();
    clip(
        match names.as_slice() {
            [] => None,
            [one] => Some(one.clone()),
            [one, two] => Some(format!("{one} and {two}")),
            [one, rest @ ..] => Some(format!("{one} and {} others", rest.len())),
        },
        NAME_CHARS,
    )
}

/// A name a reader can use, not the address of a profile.
pub(super) fn byline(raw: &str) -> Option<String> {
    let name = clip(Some(raw.to_owned()), NAME_CHARS)?;
    let name = match name.get(..3) {
        Some(by) if by.eq_ignore_ascii_case("by ") => name.get(3..)?.trim().to_owned(),
        _ => name,
    };
    (!name.contains("://") && name.chars().any(char::is_alphabetic)).then_some(name)
}

/// A few short facts that a description seldom has.
fn facts(family: Family, row: &Value, title: &str) -> Vec<String> {
    let year = || {
        let date = text(row, "datePublished").or_else(|| text(row, "dateCreated"))?;
        let year = date.get(..4)?;
        (year.bytes().all(|b| b.is_ascii_digit()) && !title.contains(year)).then(|| year.to_owned())
    };
    let list = match family {
        Family::Recipe => vec![recipe_time(row).and_then(minutes), servings(row)],
        Family::Event => vec![event_status(row), venue(row)],
        Family::Product => vec![
            text(row, "brand")
                .filter(|brand| !title.to_lowercase().contains(&brand.to_lowercase())),
            row.get("offers").and_then(offer),
        ],
        Family::Game => vec![games::systems(row)],
        Family::Book => vec![
            year(),
            number(row.get("numberOfPages"))
                .filter(|n| *n > 0)
                .map(|n| format!("{n} pages")),
        ],
        Family::Film => vec![
            year(),
            text(row, "genre"),
            text(row, "duration")
                .as_deref()
                .and_then(duration)
                .and_then(minutes),
        ],
        _ => Vec::new(),
    };
    list.into_iter().flatten().collect()
}

fn number(value: Option<&Value>) -> Option<u32> {
    let value = each(value?).first()?;
    value
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .or_else(|| value.as_str()?.trim().parse().ok())
}

fn recipe_time(row: &Value) -> Option<u32> {
    let part = |name| text(row, name).as_deref().and_then(duration);
    part("totalTime").or_else(|| {
        let (prepare, cook) = (part("prepTime"), part("cookTime"));
        (prepare.is_some() || cook.is_some())
            .then(|| prepare.unwrap_or(0).saturating_add(cook.unwrap_or(0)))
    })
}

fn servings(row: &Value) -> Option<String> {
    let value = row.get("recipeYield")?;
    if let Some(n) = number(Some(value)) {
        return (n > 0).then(|| format!("Serves {n}"));
    }
    let text = text(row, "recipeYield")?;
    let mut words = text.split_whitespace();
    if let (Some(n), Some(unit), None) = (words.next(), words.next(), words.next())
        && n.bytes().all(|b| b.is_ascii_digit() || b == b'-')
        && matches!(
            unit.to_ascii_lowercase().as_str(),
            "serving" | "servings" | "people" | "persons" | "portions"
        )
    {
        return Some(format!("Serves {n}"));
    }
    Some(text)
}

fn event_status(row: &Value) -> Option<String> {
    let status = text(row, "eventStatus")?;
    let label = match status.rsplit(['/', ':']).next()? {
        "EventCancelled" => "Cancelled",
        "EventPostponed" => "Postponed",
        "EventRescheduled" => "New date",
        _ => return None,
    };
    Some(label.into())
}

fn venue(row: &Value) -> Option<String> {
    let place = each(row.get("location")?).first()?;
    let online = place
        .get("@type")
        .and_then(Value::as_str)
        .is_some_and(|kind| kind.ends_with("VirtualLocation"));
    if online {
        return Some("Online".into());
    }
    text(place, "name").or_else(|| place.as_str().map(decode))
}

/// "NOK 699", or "From NOK 699" when there are several prices.
fn offer(offers: &Value) -> Option<String> {
    let mut found = Vec::new();
    let mut range = false;
    for offer in each(offers).iter().take(16) {
        let sale = offer
            .get("priceSpecification")
            .and_then(|price| each(price).first());
        let field = |name| {
            offer
                .get(name)
                .or_else(|| sale?.get(name))
                .filter(|value| !value.is_null())
        };
        let low = field("lowPrice").or_else(|| field("price"));
        if let (Some(low), Some(currency)) = (low.and_then(cents), field("priceCurrency")) {
            range |= field("highPrice")
                .and_then(cents)
                .is_some_and(|high| high > low);
            found.push((low, currency.as_str()?.trim().to_owned()));
        }
    }
    let (low, currency) = found.iter().min_by_key(|(price, _)| *price)?.clone();
    if found.iter().any(|(_, other)| *other != currency) {
        return None;
    }
    range |= found.iter().any(|(price, _)| *price != low);
    let price = price(low, &currency)?;
    Some(if range {
        format!("From {price}")
    } else {
        price
    })
}

/// A price as text or a number, in hundredths. `1,299.00` and `699` are both
/// used. `1.299,00` is not what the schema allows and is left out.
fn cents(value: &Value) -> Option<u64> {
    let raw = match value {
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.trim().replace([',', ' '], ""),
        _ => return None,
    };
    if value.as_str().is_some_and(|s| {
        s.rsplit_once(',')
            .is_some_and(|(_, tail)| tail.split('.').next().is_some_and(|t| t.len() != 3))
    }) {
        return None;
    }
    let (whole, part) = raw.split_once('.').unwrap_or((&raw, ""));
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty() || whole.len() > 12 || !digits(whole) || !digits(part) {
        return None;
    }
    let part = part.chars().chain("00".chars()).take(2).collect::<String>();
    let total = whole.parse::<u64>().ok()? * 100 + part.parse::<u64>().ok()?;
    (total > 0).then_some(total)
}

fn price(cents: u64, currency: &str) -> Option<String> {
    if currency.len() != 3 || !currency.bytes().all(|b| b.is_ascii_uppercase()) {
        return None;
    }
    let (whole, part) = (cents / 100, cents % 100);
    Some(if part == 0 {
        format!("{currency} {whole}")
    } else {
        format!("{currency} {whole}.{part:02}")
    })
}

/// The price in a page's own tags.
pub(super) fn tagged_price(amount: &str, currency: &str) -> Option<String> {
    price(cents(&Value::String(amount.into()))?, currency.trim())
}

/// "40 min", "1 h 24 min" or "2 h". Longer than a week is not a real time.
fn minutes(seconds: u32) -> Option<String> {
    let total = seconds / 60;
    let (hours, minutes) = (total / 60, total % 60);
    match (hours, minutes) {
        (0, 0) => None,
        _ if seconds > 7 * DAY => None,
        (0, m) => Some(format!("{m} min")),
        (h, 0) => Some(format!("{h} h")),
        (h, m) => Some(format!("{h} h {m} min")),
    }
}

/// `2027-02-06` or `2027-02-06T20:00:00+01:00`.
fn is_date(value: &str) -> bool {
    let day = value.as_bytes().get(..10).is_some_and(|day| {
        day.iter().enumerate().all(|(at, byte)| {
            if matches!(at, 4 | 7) {
                *byte == b'-'
            } else {
                byte.is_ascii_digit()
            }
        })
    });
    day && value.len() <= 35
        && value.get(10..).is_some_and(|time| {
            time.is_empty()
                || (time.starts_with('T')
                    && time
                        .bytes()
                        .all(|b| b.is_ascii_digit() || b"T:.+-Z".contains(&b)))
        })
}

/// Seconds, or an ISO 8601 duration such as `PT1H30M` and `P0DT45M`.
pub(super) fn duration(value: &str) -> Option<u32> {
    let value = value.trim();
    if let Ok(seconds) = value.parse::<u32>() {
        return Some(seconds);
    }
    let value = value.strip_prefix('P')?;
    let (days, time) = match value.split_once('T') {
        Some(split) => split,
        // Bandcamp writes `P00H03M35S`. `P3M` would be three months.
        None if value.contains(['H', 'S']) => ("", value),
        None => return None,
    };
    let mut total = match days.strip_suffix('D') {
        Some(days) => days.parse::<u32>().ok()?.checked_mul(DAY)?,
        None if days.is_empty() => 0,
        None => return None,
    };
    let mut rest = time;
    for (unit, seconds) in [('H', 3600), ('M', 60), ('S', 1)] {
        if let Some((n, next)) = rest.split_once(unit) {
            // `PT1M29.5S` has a fraction.
            let n = n.split('.').next()?.parse::<u32>().ok()?;
            total = total.checked_add(n.checked_mul(seconds)?)?;
            rest = next;
        }
    }
    (rest.is_empty() && total > 0).then_some(total)
}

#[cfg(test)]
#[path = "structured_tests.rs"]
mod tests;
