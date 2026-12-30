//! Open Graph, Twitter, JSON-LD and oEmbed cards.
//!
//! The scanner only needs the tags a preview uses. It does not build a DOM.

use reqwest::Url;
use ss_proto::v1::LinkDetails;

use super::{
    games,
    media::{self, Work},
    structured::{self, Structured},
    text::{clip, decode, visible},
};

pub(super) const TITLE_CHARS: usize = 300;
pub(super) const TEXT_CHARS: usize = 500;

/// Fields collected from one page.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Card {
    /// Page title.
    pub title: Option<String>,
    /// Page description.
    pub description: Option<String>,
    /// Absolute image URL.
    pub image: Option<String>,
    /// Other addresses the page gives for the same image, best first. Distinct
    /// photos belong in `details.images`.
    pub alternates: Vec<String>,
    /// Site name.
    pub site_name: Option<String>,
    /// Structured metadata, never executable embed markup.
    pub details: LinkDetails,
    /// Discovered oEmbed document.
    pub oembed: Option<String>,
    /// What the page says of a song, show or video, for `media.rs`.
    pub work: Work,
}

/// Reads preview fields from an HTML document. `docs/plan/notes/link-metadata.md`
/// has the order in which they are used.
#[must_use]
pub(crate) fn parse_html(body: &str, page: &Url) -> Card {
    let mut slots = MetaSlots::default();
    let mut doc_title = None;
    let mut oembed = None;
    let mut details = LinkDetails::default();
    let mut icon = None;
    let mut structured = Structured::default();
    let mut rest = body;
    while let Some(start) = rest.find('<') {
        rest = rest.get(start..).unwrap_or("");
        if title_open(rest) {
            doc_title.get_or_insert_with(|| text_until(rest, "</title>"));
        }
        if let Some(tag) = element(rest) {
            if tag.name == "meta" {
                take_meta(&tag, &mut slots, &mut details, page);
            }
            if tag.name == "link" {
                take_link(&tag, &mut oembed);
                take_icon(&tag, &mut icon);
            }
            rest = tag.rest;
            if tag.name == "script" {
                let Some(end) = rest
                    .as_bytes()
                    .windows(9)
                    .position(|s| s.eq_ignore_ascii_case(b"</script>"))
                else {
                    break;
                };
                let (data, tail) = rest.split_at(end);
                if tag
                    .attr("type")
                    .is_some_and(|v| v.trim().eq_ignore_ascii_case("application/ld+json"))
                {
                    structured.read(data);
                }
                rest = tail.get(9..).unwrap_or_default();
            }
        } else {
            rest = rest.get(1..).unwrap_or("");
        }
    }
    slots.doc_title = doc_title;
    details.icon = icon.and_then(|(_, href)| absolute(page, Some(&href)));
    let article = details.kind.as_deref() == Some("article");
    let title = slots.title().cloned();
    let profile = structured.profile.take();
    let mut found = structured
        .choose(page, title.as_deref(), article)
        .unwrap_or_default();
    found.work.profile = profile;
    slots.finish(
        page,
        details,
        found,
        oembed.and_then(|href| absolute(page, Some(&href))),
    )
}

impl MetaSlots {
    /// What the page calls itself.
    fn title(&self) -> Option<&String> {
        self.og_title
            .as_ref()
            .or(self.twitter_title.as_ref())
            .or(self.doc_title.as_ref())
    }

    /// Fills in what the page's own tags left out from `found`, the thing its
    /// structured data says it is about.
    fn finish(
        self,
        page: &Url,
        mut details: LinkDetails,
        found: Card,
        oembed: Option<String>,
    ) -> Card {
        let site_name = clip(self.site_name, TITLE_CHARS);
        let more = found.details;
        details.author = details
            .author
            .or_else(|| structured::authors(&self.citation_authors))
            .or(more.author)
            // "Example" is no byline for a page on Example.
            .filter(|author| site_name.as_ref() != Some(author));
        details.duration = details.duration.or(more.duration);
        details.published = details.published.or(more.published);
        details.kind = more.kind.or(details.kind);
        details.count = more.count.or(details.count);
        details.handle = details.handle.or(more.handle);
        details.avatar = more.avatar;
        details.quote = more.quote;
        details.quote_author = more.quote_author;
        details.starts = more.starts;
        details.facts = more.facts;
        // A game is not shown with a price, and other things are.
        if details.facts.is_empty()
            && details.kind.as_deref() != Some(games::GAME)
            && let (Some(amount), Some(currency)) = (self.price, self.currency)
        {
            details
                .facts
                .extend(structured::tagged_price(&amount, &currency));
        }
        let mut work = found.work;
        work.live |= self.live;
        work.ended |= self.live && self.ended;
        work.peertube = self.peertube;
        work.page_title = clip(self.og_title.clone().map(plain), TITLE_CHARS)
            .map(|title| without_site(title, site_name.as_deref()));
        let mut addresses = [self.og_image, self.og_secure_image, self.twitter_image]
            .into_iter()
            .filter_map(|raw| absolute(page, raw.as_deref()));
        let image = addresses.next().or(found.image.clone());
        let photo = found.image.filter(|_| found.alternates.is_empty());
        for candidate in photo.into_iter().chain(more.images) {
            if details.images.len() < 2
                && image.as_ref() != Some(&candidate)
                && !details.images.contains(&candidate)
            {
                details.images.push(candidate);
            }
        }
        let title = self
            .og_title
            .or(self.twitter_title)
            .or(found.title)
            .or(self.doc_title);
        Card {
            details,
            title: clip(title.map(plain), TITLE_CHARS)
                .map(|title| without_site(title, site_name.as_deref())),
            description: clip(
                self.og_description
                    .or(self.twitter_description)
                    .or(found.description)
                    .or(self.meta_description)
                    .map(words),
                TEXT_CHARS,
            ),
            image,
            // Repeats are dropped when the card is stored.
            alternates: addresses.chain(found.alternates).collect(),
            site_name,
            oembed,
            work,
        }
    }
}

/// Many sites encode their text twice, which would show as `&quot;`.
#[expect(clippy::needless_pass_by_value, reason = "maps an owned text")]
fn plain(text: String) -> String {
    decode(&text)
}

/// The same for a longer text, which can also hold a site's own markup.
fn words(text: String) -> String {
    let text = plain(text);
    if text.contains("</") {
        visible(&text)
    } else {
        text
    }
}

/// "Parasite | Rotten Tomatoes" is "Parasite". The card has the site already.
fn without_site(title: String, site: Option<&str>) -> String {
    let short = site
        .and_then(|site| title.strip_suffix(site))
        .and_then(|rest| {
            [" | ", " - ", " – ", " — ", " · ", " • "]
                .iter()
                .find_map(|mark| rest.strip_suffix(mark))
        })
        .map(str::trim_end)
        .filter(|rest| !rest.is_empty())
        .map(str::to_owned);
    short.unwrap_or(title)
}

/// Whether a card says something about its link. A file can be called
/// anything, even `login.pdf`.
pub(super) fn shows(title: Option<&str>, details: Option<&LinkDetails>) -> bool {
    details.is_some_and(|details| details.format.is_some()) || useful(title)
}

/// Drop login, consent and generic provider shells even if they offer a logo.
/// Unknown providers still need a real title, not just an icon or description.
pub(super) fn useful(title: Option<&str>) -> bool {
    let Some(title) = title else { return false };
    let normalized = title.trim().to_lowercase();
    !matches!(
        normalized.as_str(),
        "" | "x"
            | "twitter"
            | "google photos"
            | "google maps"
            | "bluesky"
            | "post not found"
            | "content unavailable"
            | "youtube"
            | "- youtube"
            | "x. it’s what’s happening"
            | "x. it's what's happening"
            | "private video"
            | "video unavailable"
            | "access denied"
            | "error"
            | "tiktok - make your day"
            | "robot or human?"
    ) && ![
        "log in",
        "login",
        "sign in",
        "sign up",
        "logg inn",
        "logga in",
        "log ind",
        "page not found",
        "before you continue",
        "this video is private",
        "this post is unavailable",
        "these posts are protected",
        // Checks for automated visitors.
        "just a moment",
        "client challenge",
        "human verification",
        "security check",
        "attention required!",
        "are you a robot?",
        "access to this page has been denied",
    ]
    .iter()
    .any(|prompt| {
        normalized == *prompt
            || normalized
                .strip_prefix(prompt)
                .is_some_and(|tail| tail.starts_with([' ', '|', '-', '/', '.', '…']))
    })
}

/// Fills gaps in `card` from an oEmbed JSON document.
pub(crate) fn merge_oembed(card: &mut Card, body: &str, page: &Url) {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(body) else {
        return;
    };
    if media::merge(card, &value, page) || games::merge(card, &value, page) {
        return;
    }
    let text = |key: &str| {
        value
            .get(key)
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
    };
    let words = |key: &str| text(key).map(|value| decode(&value));
    if let Some(author) = clip(words("author_name"), 100) {
        card.details.author = Some(author);
    }
    if let Some(length) = value
        .get("duration")
        .and_then(serde_json::Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
    {
        card.details.duration = Some(length);
    }
    if matches!(
        page.host_str(),
        Some("publish.x.com" | "publish.twitter.com" | "embed.bsky.app")
    ) {
        if let Some(handle) = text("author_url")
            .and_then(|v| Url::parse(&v).ok())
            .and_then(|url| url.path_segments()?.next_back().map(str::to_owned))
        {
            card.details.handle = clip(Some(format!("@{handle}")), 100);
        }
        // Only use the plain first paragraph. Never send provider HTML to the webview.
        if let Some(html) = text("html")
            && let Some((_, paragraph)) = html.split_once("<p")
            && let Some((_, body)) = paragraph.split_once('>')
            && let Some((content, _)) = body.split_once("</p>")
            && let Some(description) = clip(Some(visible(content)), TEXT_CHARS)
        {
            card.description = Some(description);
            if !useful(card.title.as_deref()) {
                card.title.clone_from(&card.details.author);
            }
        }
    }
    if let Some(title) = words("title").filter(|title| useful(Some(title))) {
        card.title = clip(Some(title), TITLE_CHARS);
    }
    if card.description.is_none() {
        card.description = clip(text("description").map(|v| visible(&v)), TEXT_CHARS);
    }
    if let Some(thumbnail) = absolute(page, text("thumbnail_url").as_deref()) {
        if card.image.is_none() {
            card.image = Some(thumbnail);
        } else {
            card.alternates.push(thumbnail);
        }
    }
    if card.site_name.is_none() {
        card.site_name = clip(words("provider_name"), TITLE_CHARS);
    }
}

pub(super) struct Tag<'a> {
    name: String,
    attrs: Vec<(String, String)>,
    /// Everything after the tag.
    pub rest: &'a str,
}

/// Every tag of a page, in order. Provider modules use it for what a preview
/// does not read in general.
pub(super) fn tags(body: &str) -> impl Iterator<Item = Tag<'_>> {
    let mut rest = body;
    std::iter::from_fn(move || {
        loop {
            rest = rest.get(rest.find('<')?..)?;
            if let Some(tag) = element(rest) {
                rest = tag.rest;
                return Some(tag);
            }
            rest = rest.get(1..)?;
        }
    })
}

/// The content of a `<meta>` tag, as the page wrote it.
pub(super) fn meta(body: &str, name: &str) -> Option<String> {
    tags(body)
        .filter(|tag| tag.name == "meta")
        .find(|tag| tag.attr("property").or_else(|| tag.attr("name")) == Some(name))
        .and_then(|tag| tag.attr("content").map(decode))
}

#[derive(Default)]
struct MetaSlots {
    og_title: Option<String>,
    twitter_title: Option<String>,
    og_description: Option<String>,
    twitter_description: Option<String>,
    meta_description: Option<String>,
    og_image: Option<String>,
    og_secure_image: Option<String>,
    twitter_image: Option<String>,
    site_name: Option<String>,
    doc_title: Option<String>,
    price: Option<String>,
    currency: Option<String>,
    /// Papers list each author on its own.
    citation_authors: Vec<serde_json::Value>,
    /// A live broadcast, and whether it has an end.
    live: bool,
    ended: bool,
    /// Made by `PeerTube`.
    peertube: bool,
}

fn take_meta(tag: &Tag<'_>, slots: &mut MetaSlots, details: &mut LinkDetails, page: &Url) {
    let key = tag
        .attr("property")
        .or_else(|| tag.attr("name"))
        .or_else(|| tag.attr("itemprop"))
        .unwrap_or("")
        .to_ascii_lowercase();
    let Some(value) = tag.attr("content").map(str::trim).filter(|v| !v.is_empty()) else {
        return;
    };
    match key.as_str() {
        "author" | "article:author" | "book:author" => {
            if let Some(name) = structured::byline(&decode(value)) {
                details.author = Some(name);
            }
        }
        "citation_author" if slots.citation_authors.len() < 200 => {
            // "Vaswani, Ashish" in most archives.
            let name = decode(value);
            let name = match name.split_once(", ") {
                Some((last, first)) if !first.contains(',') => format!("{first} {last}"),
                _ => name,
            };
            slots.citation_authors.push(name.into());
        }
        "twitter:creator" => details.handle = clip(Some(decode(value)), 100),
        "article:published_time"
        | "datepublished"
        | "citation_date"
        | "citation_publication_date" => {
            // Archives write `2017/06/12`.
            details.published = clip(Some(value.replace('/', "-")), 40);
        }
        "og:type" => details.kind = clip(Some(value.to_lowercase()), 40),
        "video:duration" | "og:video:duration" | "duration" => {
            details.duration = structured::duration(value);
        }
        // Spotify's length of a song.
        "music:duration" if details.duration.is_none() => {
            details.duration = structured::duration(value);
        }
        "numtracks" if details.count.is_none() => details.count = value.parse().ok(),
        "islivebroadcast" => slots.live = value.eq_ignore_ascii_case("true"),
        "enddate" => slots.ended = true,
        "og:platform" => slots.peertube = value == "PeerTube",
        "og:image" | "og:image:url" if slots.og_image.is_some() && details.images.len() < 2 => {
            if let Some(image) = absolute(page, Some(&decode(value)))
                && !details.images.contains(&image)
                && absolute(page, slots.og_image.as_deref()).as_ref() != Some(&image)
            {
                details.images.push(image);
            }
        }
        _ => {}
    }
    let slot = match key.as_str() {
        "og:title" => &mut slots.og_title,
        "twitter:title" => &mut slots.twitter_title,
        "og:description" => &mut slots.og_description,
        "twitter:description" => &mut slots.twitter_description,
        "description" => &mut slots.meta_description,
        "og:image" | "og:image:url" => &mut slots.og_image,
        // The same picture as the `og:image` before it.
        "og:image:secure_url" if details.images.is_empty() => &mut slots.og_secure_image,
        "twitter:image" | "twitter:image:src" => &mut slots.twitter_image,
        "og:site_name" => &mut slots.site_name,
        "product:price:amount" | "og:price:amount" => &mut slots.price,
        "product:price:currency" | "og:price:currency" => &mut slots.currency,
        _ => return,
    };
    if slot.is_none() {
        *slot = Some(decode(value));
    }
}

fn take_link(tag: &Tag<'_>, oembed: &mut Option<String>) {
    let rel = tag.attr("rel").unwrap_or("").to_ascii_lowercase();
    let Some(href) = tag.attr("href") else {
        return;
    };
    if oembed.is_none() {
        let kind = tag.attr("type").unwrap_or("").to_ascii_lowercase();
        if rel.split_whitespace().any(|item| item == "alternate") && kind.contains("oembed")
            // Some offer XML first, and the server reads JSON.
            && !kind.contains("xml")
        {
            *oembed = Some(decode(href));
        }
    }
}

/// Keeps the icon that fits its small place best: at least 48 pixels, for
/// dense screens, and otherwise as large as there is. The server can't draw
/// SVG and ICO files, so a site with nothing else has no icon.
fn take_icon(tag: &Tag<'_>, icon: &mut Option<(u32, String)>) {
    let rel = tag.attr("rel").unwrap_or("").to_ascii_lowercase();
    let touch = rel.contains("apple-touch-icon");
    let Some(href) = tag.attr("href").map(decode) else {
        return;
    };
    let path = href.split(['?', '#']).next().unwrap_or_default();
    let ends = |ending: &str| path.to_ascii_lowercase().ends_with(ending);
    let kind = tag.attr("type").unwrap_or("").to_ascii_lowercase();
    if !(touch || rel.split_whitespace().any(|item| item == "icon"))
        || ends(".svg")
        || ends(".ico")
        || kind.contains("svg")
        || href.starts_with("data:")
    {
        return;
    }
    let side = tag
        .attr("sizes")
        .and_then(|sizes| {
            let sides = sizes.split_whitespace().filter_map(|size| {
                size.to_ascii_lowercase()
                    .split_once('x')?
                    .0
                    .parse::<u32>()
                    .ok()
            });
            sides.max()
        })
        // What these are when nothing is said.
        .unwrap_or(if touch { 180 } else { 32 });
    let rank = if side < 48 {
        side
    } else {
        5000 - side.min(4900)
    };
    if icon.as_ref().is_none_or(|(best, _)| rank > *best) {
        *icon = Some((rank, href));
    }
}

fn title_open(rest: &str) -> bool {
    let Some(bytes) = rest.as_bytes().get(..6) else {
        return false;
    };
    bytes.eq_ignore_ascii_case(b"<title")
        && rest
            .as_bytes()
            .get(6)
            .is_some_and(|byte| byte.is_ascii_whitespace() || *byte == b'>')
}

fn text_until(rest: &str, end_tag: &str) -> String {
    let after = rest
        .find('>')
        .and_then(|index| rest.get(index.saturating_add(1)..))
        .unwrap_or("");
    let lower = after.to_ascii_lowercase();
    let text = lower
        .find(&end_tag.to_ascii_lowercase())
        .and_then(|end| after.get(..end))
        .unwrap_or("");
    decode(text).trim().to_owned()
}

fn element(input: &str) -> Option<Tag<'_>> {
    let bytes = input.as_bytes();
    if bytes.first() != Some(&b'<') {
        return None;
    }
    let mut index = 1;
    while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
        index = index.saturating_add(1);
    }
    let name_at = index;
    while bytes.get(index).is_some_and(u8::is_ascii_alphanumeric) {
        index = index.saturating_add(1);
    }
    if index == name_at {
        return None;
    }
    let name = input.get(name_at..index)?.to_ascii_lowercase();
    let mut attrs = Vec::new();
    while let Some(byte) = bytes.get(index) {
        if *byte == b'>' {
            index = index.saturating_add(1);
            break;
        }
        if byte.is_ascii_whitespace() {
            index = index.saturating_add(1);
            continue;
        }
        if *byte == b'/' {
            index = index.saturating_add(1);
            continue;
        }
        let key_at = index;
        while bytes
            .get(index)
            .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'-' || *byte == b':')
        {
            index = index.saturating_add(1);
        }
        if index == key_at {
            // Not an attribute name (`*`, `<`, a quote, non-ASCII). Skip one
            // character so the scan always advances; fuzzing found a hang here.
            let width = input
                .get(index..)
                .and_then(|tail| tail.chars().next())
                .map_or(1, char::len_utf8);
            index = index.saturating_add(width);
            continue;
        }
        let key = input.get(key_at..index)?.to_ascii_lowercase();
        while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
            index = index.saturating_add(1);
        }
        let value = if bytes.get(index) == Some(&b'=') {
            index = index.saturating_add(1);
            while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
                index = index.saturating_add(1);
            }
            read_value(input, &mut index)
        } else {
            String::new()
        };
        if !key.is_empty() {
            attrs.push((key, value));
        }
    }
    Some(Tag {
        name,
        attrs,
        rest: input.get(index..).unwrap_or(""),
    })
}

fn read_value(input: &str, index: &mut usize) -> String {
    let bytes = input.as_bytes();
    let quote = bytes.get(*index).copied();
    if matches!(quote, Some(b'"' | b'\'')) {
        *index = index.saturating_add(1);
        let start = *index;
        while bytes.get(*index).is_some_and(|byte| Some(*byte) != quote) {
            *index = index.saturating_add(1);
        }
        let value = input.get(start..*index).unwrap_or("").to_owned();
        if bytes.get(*index) == quote.as_ref() {
            *index = index.saturating_add(1);
        }
        value
    } else {
        let start = *index;
        while bytes
            .get(*index)
            .is_some_and(|byte| !byte.is_ascii_whitespace() && *byte != b'>')
        {
            *index = index.saturating_add(1);
        }
        input.get(start..*index).unwrap_or("").to_owned()
    }
}

pub(super) fn absolute(page: &Url, raw: Option<&str>) -> Option<String> {
    // Some sites encode an address twice, or inside JSON.
    let raw = raw?.trim().replace("&amp;", "&");
    if raw.is_empty() {
        return None;
    }
    let url = page.join(&raw).ok()?;
    if matches!(url.scheme(), "http" | "https")
        && url.username().is_empty()
        && url.password().is_none()
        && url.as_str().len() <= 8192
    {
        Some(url.to_string())
    } else {
        None
    }
}

impl Tag<'_> {
    pub(super) fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

#[cfg(test)]
mod tests {
    use reqwest::Url;

    use super::{merge_oembed, parse_html};

    #[test]
    fn open_graph_beats_title_and_favicon() {
        let page = Url::parse("https://example.com/post").unwrap();
        let card = parse_html(
            r#"<html><head>
            <title>Fallback</title>
            <meta name="description" content="plain">
            <meta property="og:title" content="Hello &amp; co">
            <meta property="og:description" content="A page">
            <meta property="og:image" content="/cover.png">
            <meta property="og:site_name" content="Example">
            <link rel="icon" href="/favicon.ico">
            </head></html>"#,
            &page,
        );
        assert_eq!(card.title.as_deref(), Some("Hello & co"));
        assert_eq!(card.description.as_deref(), Some("A page"));
        assert_eq!(card.image.as_deref(), Some("https://example.com/cover.png"));
        assert_eq!(card.site_name.as_deref(), Some("Example"));
    }

    #[test]
    fn stray_characters_inside_a_tag_do_not_stall_the_scan() {
        let page = Url::parse("https://example.com/").unwrap();
        // The first input is the fuzzer's minimized hang.
        for body in [
            "*<q\u{fffd}*9",
            "<meta <",
            "<meta \"content\"=x property=og:title content=Hi>",
            "<meta =x property='og:title' content='Hi'>",
            "<meta \u{e9}\u{e9} property=og:title content=Hi>",
        ] {
            let card = parse_html(body, &page);
            assert!(card.title.is_none() || card.title.as_deref() == Some("Hi"));
        }
        let card = parse_html("<meta * property=og:title content=Hi>", &page);
        assert_eq!(card.title.as_deref(), Some("Hi"));
    }

    #[test]
    fn structured_gallery_is_bounded_and_does_not_replace_open_graph() {
        let page = Url::parse("https://example.org/item").unwrap();
        let card = parse_html(
            r#"<meta property="og:title" content="Bergen">
          <meta property="og:image" content="/one">
          <script type="application/ld+json">{"@graph":[{"@type":"PhotoAlbum","name":"Alternate",
            "numberOfItems":26,"duration":"PT1H12M3S","image":["/one",{"url":"/two"},"/three","/four"],
            "author":{"name":"Liv","alternateName":"@liv","image":"data:bad"}}]}</SCRIPT>"#,
            &page,
        );
        assert_eq!(card.title.as_deref(), Some("Bergen"));
        assert_eq!(card.details.count, Some(26));
        assert_eq!(card.details.duration, Some(4323));
        assert_eq!(card.details.author.as_deref(), Some("Liv"));
        assert_eq!(card.details.handle.as_deref(), Some("@liv"));
        assert!(card.details.avatar.is_none());
        assert_eq!(
            card.details.images,
            ["https://example.org/two", "https://example.org/three"]
        );
    }

    #[test]
    fn other_addresses_of_the_main_image_are_kept_apart_from_photos() {
        let page = Url::parse("https://example.org/item").unwrap();
        let mut card = parse_html(
            r#"<meta property="og:image" content="/one">
          <meta property="og:image:secure_url" content="/one-secure">
          <meta property="og:image" content="/two">
          <meta property="og:image:secure_url" content="/two-secure">
          <meta name="twitter:image" content="/one-small">"#,
            &page,
        );
        let oembed = r#"{"thumbnail_url":"/one-thumb"}"#;
        merge_oembed(&mut card, oembed, &page);
        assert_eq!(card.image.as_deref(), Some("https://example.org/one"));
        assert_eq!(card.details.images, ["https://example.org/two"]);
        assert_eq!(
            card.alternates,
            [
                "https://example.org/one-secure",
                "https://example.org/one-small",
                "https://example.org/one-thumb",
            ]
        );
        // Pictures of the one thing a page is about can stand in too.
        let card = parse_html(
            r#"<meta property="og:title" content="Kettle">
          <meta property="og:image" content="/gone">
          <script type="application/ld+json">{"@type":"Product","name":"Kettle",
            "image":["/kettle.jpg","/lid.jpg"]}</script>"#,
            &page,
        );
        assert_eq!(card.image.as_deref(), Some("https://example.org/gone"));
        assert_eq!(
            card.alternates,
            [
                "https://example.org/kettle.jpg",
                "https://example.org/lid.jpg"
            ]
        );
        assert_eq!(card.details.images, Vec::<String>::new());
        // An address that can't be used doesn't hide the next one.
        let card = parse_html(
            r#"<meta property="og:image" content="data:image/png,x">
          <meta name="twitter:image" content="/small">"#,
            &page,
        );
        assert_eq!(card.image.as_deref(), Some("https://example.org/small"));
        assert_eq!(card.alternates, Vec::<String>::new());
    }

    #[test]
    fn oembed_post_uses_plain_text_only() {
        let page = Url::parse("https://publish.x.com/oembed").unwrap();
        let mut card = parse_html("<title>X</title>", &page);
        merge_oembed(
            &mut card,
            r#"{"author_url":"https://x.com/liv","author_name":"Liv",
          "html":"<blockquote><p lang='en'>Hello &amp; <a href='bad'>goodbye</a></p><script>bad()</script></blockquote>"}"#,
            &page,
        );
        assert_eq!(card.title.as_deref(), Some("Liv"));
        assert_eq!(card.details.handle.as_deref(), Some("@liv"));
        assert_eq!(card.description.as_deref(), Some("Hello & goodbye"));
        assert!(!super::useful(Some("Sign in - Google Accounts")));
    }

    #[test]
    fn oembed_fills_missing_image() {
        let page = Url::parse("https://example.com/watch").unwrap();
        let mut card = parse_html("<title>Watch</title>", &page);
        merge_oembed(
            &mut card,
            r#"{"title":"Clip","provider_name":"Tube","thumbnail_url":"https://i.example/t.jpg"}"#,
            &page,
        );
        assert_eq!(card.title.as_deref(), Some("Clip"));
        assert_eq!(card.site_name.as_deref(), Some("Tube"));
        assert_eq!(card.image.as_deref(), Some("https://i.example/t.jpg"));
    }
}
