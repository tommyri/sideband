//! Open Graph, Twitter, JSON-LD and oEmbed cards.
//!
//! The scanner only needs the tags a preview uses. It does not build a DOM.

use reqwest::Url;
use ss_proto::v1::LinkDetails;

const TITLE_CHARS: usize = 300;
const TEXT_CHARS: usize = 500;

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
}

/// Reads preview fields from an HTML document.
#[must_use]
pub(crate) fn parse_html(body: &str, page: &Url) -> Card {
    let mut slots = MetaSlots::default();
    let mut doc_title = None;
    let mut oembed = None;
    let mut details = LinkDetails::default();
    let mut structured = Card::default();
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
                let after = tail.get(9..).unwrap_or_default();
                if tag
                    .attr("type")
                    .is_some_and(|v| v.eq_ignore_ascii_case("application/ld+json"))
                    && data.len() <= 131_072
                    && let Ok(value) = serde_json::from_str::<serde_json::Value>(data)
                {
                    structured_data(&mut structured, &value, page);
                }
                rest = after;
            }
        } else {
            rest = rest.get(1..).unwrap_or("");
        }
    }
    let MetaSlots {
        og_title,
        twitter_title,
        og_description,
        twitter_description,
        meta_description,
        og_image,
        og_secure_image,
        twitter_image,
        site_name,
    } = slots;
    details.author = details.author.or(structured.details.author);
    details.duration = details.duration.or(structured.details.duration);
    details.published = details.published.or(structured.details.published);
    details.kind = structured.details.kind.or(details.kind);
    details.count = structured.details.count;
    details.handle = details.handle.or(structured.details.handle);
    details.avatar = structured.details.avatar;
    details.quote = structured.details.quote;
    details.quote_author = structured.details.quote_author;
    let mut addresses = [og_image, og_secure_image, twitter_image]
        .into_iter()
        .filter_map(|raw| absolute(page, raw.as_deref()));
    let image = addresses.next().or(structured.image.clone());
    for candidate in structured
        .image
        .into_iter()
        .chain(structured.details.images)
    {
        if details.images.len() < 2
            && image.as_ref() != Some(&candidate)
            && !details.images.contains(&candidate)
        {
            details.images.push(candidate);
        }
    }
    Card {
        details,
        title: clip(
            og_title
                .or(twitter_title)
                .or(structured.title)
                .or(doc_title),
            TITLE_CHARS,
        ),
        description: clip(
            og_description
                .or(twitter_description)
                .or(structured.description)
                .or(meta_description),
            TEXT_CHARS,
        ),
        image,
        // Repeats are dropped when the card is stored.
        alternates: addresses.collect(),
        site_name: clip(site_name, TITLE_CHARS),
        oembed: oembed.and_then(|href| absolute(page, Some(&href))),
    }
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
            | "just a moment..."
            | "error"
    ) && ![
        "log in",
        "login",
        "sign in",
        "sign up",
        "before you continue",
        "this video is private",
        "this post is unavailable",
        "these posts are protected",
    ]
    .iter()
    .any(|prompt| {
        normalized == *prompt
            || normalized
                .strip_prefix(prompt)
                .is_some_and(|tail| tail.starts_with([' ', '|', '-', '/']))
    })
}

/// Fills gaps in `card` from an oEmbed JSON document.
pub(crate) fn merge_oembed(card: &mut Card, body: &str, page: &Url) {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(body) else {
        return;
    };
    let text = |key: &str| {
        value
            .get(key)
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
    };
    if let Some(author) = clip(text("author_name"), 100) {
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
        {
            let mut visible = String::new();
            let mut in_tag = false;
            for c in content.chars() {
                match c {
                    '<' => {
                        in_tag = true;
                        visible.push(' ');
                    }
                    '>' => in_tag = false,
                    _ if !in_tag => visible.push(c),
                    _ => {}
                }
            }
            if let Some(description) = clip(Some(decode(&visible)), TEXT_CHARS) {
                card.description = Some(description);
                if !useful(card.title.as_deref()) {
                    card.title.clone_from(&card.details.author);
                }
            }
        }
    }
    if let Some(title) = text("title") {
        card.title = clip(Some(title), TITLE_CHARS);
    }
    if card.description.is_none() {
        card.description = clip(text("description"), TEXT_CHARS);
    }
    if let Some(thumbnail) = absolute(page, text("thumbnail_url").as_deref()) {
        if card.image.is_none() {
            card.image = Some(thumbnail);
        } else {
            card.alternates.push(thumbnail);
        }
    }
    if card.site_name.is_none() {
        card.site_name = clip(text("provider_name"), TITLE_CHARS);
    }
}

fn duration(value: &str) -> Option<u32> {
    if let Ok(seconds) = value.parse::<u32>() {
        return Some(seconds);
    }
    let mut rest = value.strip_prefix("PT")?;
    let mut seconds = 0_u32;
    for (unit, multiplier) in [('H', 3600), ('M', 60), ('S', 1)] {
        if let Some((n, next)) = rest.split_once(unit) {
            seconds = seconds.checked_add(n.parse::<u32>().ok()?.checked_mul(multiplier)?)?;
            rest = next;
        }
    }
    (rest.is_empty() && seconds > 0).then_some(seconds)
}

fn structured_data(card: &mut Card, value: &serde_json::Value, page: &Url) {
    use serde_json::Value;
    let rows = value.get("@graph").unwrap_or(value);
    let list = rows
        .as_array()
        .map_or_else(|| std::slice::from_ref(rows), Vec::as_slice);
    for row in list.iter().take(24) {
        let field = |name: &str| row.get(name).and_then(Value::as_str);
        let Some(kind) = field("@type") else { continue };
        if !matches!(
            kind,
            "Article"
                | "NewsArticle"
                | "BlogPosting"
                | "Recipe"
                | "Product"
                | "Event"
                | "VideoObject"
                | "MusicRecording"
                | "ImageGallery"
                | "PhotoAlbum"
                | "SocialMediaPosting"
                | "Place"
        ) {
            continue;
        }
        let Some(title) = field("headline").or_else(|| field("name")) else {
            continue;
        };
        card.title = clip(Some(title.to_owned()), TITLE_CHARS);
        card.details.kind = Some(kind.to_ascii_lowercase());
        card.details.published = clip(field("datePublished").map(str::to_owned), 40);
        card.details.duration = field("duration").and_then(duration);
        card.details.count = row
            .get("numberOfItems")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok());
        if kind == "SocialMediaPosting"
            && let Some(quote) = row
                .get("sharedContent")
                .filter(|q| q.get("@type").and_then(Value::as_str) == Some("SocialMediaPosting"))
        {
            card.details.quote = clip(
                quote
                    .get("articleBody")
                    .or_else(|| quote.get("text"))
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                TEXT_CHARS,
            );
            card.details.quote_author = clip(
                quote
                    .pointer("/author/name")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                100,
            );
        }
        if let Some(author) = row.get("author").or_else(|| row.get("byArtist")) {
            let author = author.get(0).unwrap_or(author);
            card.details.handle = clip(
                author
                    .get("alternateName")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                100,
            );
            card.details.avatar = absolute(
                page,
                author
                    .pointer("/image/url")
                    .or_else(|| author.get("image"))
                    .and_then(Value::as_str),
            );
            card.details.author = clip(
                author
                    .get("name")
                    .unwrap_or(author)
                    .as_str()
                    .map(str::to_owned),
                100,
            );
        }
        if let Some(image) = row.get("thumbnailUrl").or_else(|| row.get("image")) {
            let items = image
                .as_array()
                .map_or_else(|| std::slice::from_ref(image), Vec::as_slice);
            let mut urls = items
                .iter()
                .take(8)
                .filter_map(|v| absolute(page, v.get("url").unwrap_or(v).as_str()));
            card.image = urls.next();
            card.details.images = urls.take(2).collect();
        }
        card.description = structured_description(row, kind);
        break;
    }
}

fn structured_description(row: &serde_json::Value, kind: &str) -> Option<String> {
    use serde_json::Value;
    let field = |name: &str| row.get(name).and_then(Value::as_str);
    let facts = match kind {
        "Recipe" => [
            field("totalTime")
                .and_then(duration)
                .map(|t| format!("{} min", t / 60)),
            field("recipeYield").map(str::to_owned),
        ],
        "Event" => [
            field("startDate").map(str::to_owned),
            row.pointer("/location/name")
                .and_then(Value::as_str)
                .map(str::to_owned),
        ],
        "Product" => [
            row.pointer("/offers/priceCurrency")
                .and_then(Value::as_str)
                .map(str::to_owned),
            row.pointer("/offers/price")
                .filter(|p| p.is_string() || p.is_number())
                .map(|p| p.as_str().map_or_else(|| p.to_string(), str::to_owned)),
        ],
        _ => [None, None],
    }
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();
    clip(
        if facts.is_empty() {
            field("description")
                .or_else(|| field("articleBody"))
                .or_else(|| field("text"))
                .map(str::to_owned)
        } else {
            Some(facts.join(if kind == "Product" { " " } else { " · " }))
        },
        TEXT_CHARS,
    )
}

struct Tag<'a> {
    name: String,
    attrs: Vec<(String, String)>,
    rest: &'a str,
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
        "author" | "article:author" if !value.starts_with("http") => {
            details.author = clip(Some(decode(value)), 100);
        }
        "twitter:creator" => details.handle = clip(Some(decode(value)), 100),
        "article:published_time" | "datepublished" => {
            details.published = clip(Some(value.to_owned()), 40);
        }
        "og:type" => details.kind = clip(Some(value.to_lowercase()), 40),
        "video:duration" | "og:video:duration" | "duration" => {
            details.duration = duration(value);
        }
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
        if rel.split_whitespace().any(|item| item == "alternate") && kind.contains("oembed") {
            *oembed = Some(decode(href));
        }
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

fn absolute(page: &Url, raw: Option<&str>) -> Option<String> {
    let raw = raw?.trim();
    if raw.is_empty() {
        return None;
    }
    let url = page.join(raw).ok()?;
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

fn clip(value: Option<String>, max: usize) -> Option<String> {
    let text = value?.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        None
    } else {
        Some(text.chars().take(max).collect())
    }
}

fn decode(value: &str) -> String {
    value
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

impl Tag<'_> {
    fn attr(&self, name: &str) -> Option<&str> {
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
