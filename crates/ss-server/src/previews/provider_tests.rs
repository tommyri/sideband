//! Pages as each provider served them to the server in December 2026, cut
//! down to the tags a preview reads.

use reqwest::Url;

use super::{NewLinkPreview, parse, provider_labels, stored};
use crate::db::PreviewStatus;

/// The card a reader gets for `url`, with its page and optional oEmbed answer.
pub(super) fn card(url: &str, page: &str, oembed: Option<(&str, &str)>) -> NewLinkPreview {
    let address = Url::parse(url).unwrap();
    let mut card = parse::parse_html(page, &address);
    if let Some((endpoint, body)) = oembed {
        parse::merge_oembed(&mut card, body, &Url::parse(endpoint).unwrap());
    }
    provider_labels(&mut card, &address, page);
    stored(url, card)
}

fn avatar(row: &NewLinkPreview) -> Option<&str> {
    row.details.as_ref()?.avatar.as_deref()
}

const POST: &str = "https://bsky.app/profile/liv.test/post/3n5om";
const PORTRAIT: &str = "https://cdn.bsky.app/img/avatar_thumbnail/plain/did:plc:liv/face";
const PHOTO: &str = "https://cdn.bsky.app/img/feed_thumbnail/plain/did:plc:liv/";

fn bluesky(images: &[&str]) -> NewLinkPreview {
    let mut page = r#"<meta property="og:site_name" content="Bluesky Social">
        <meta property="og:type" content="article">
        <meta property="og:title" content="Liv (@liv.test)">"#
        .to_owned();
    page.extend(images.iter().map(|image| {
        format!(
            r#"<meta property="og:image" content="{image}">
               <meta property="twitter:image" content="{image}">"#
        )
    }));
    let answer = r#"{"author_name":"Liv (@liv.test)","author_url":"https://bsky.app/profile/liv.test",
        "html":"<blockquote><p lang=\"en\">Low tide</p>&mdash; Liv</blockquote>"}"#;
    card(POST, &page, Some(("https://embed.bsky.app/oembed", answer)))
}

#[test]
fn bluesky_posts_show_their_own_pictures() {
    let photo = |name: &str| format!("{PHOTO}{name}");
    let (a, b, c) = (photo("a"), photo("b"), photo("c"));
    let row = bluesky(&[&a, &b, &c]);
    assert_eq!(row.image_url.as_deref(), Some(a.as_str()));
    // A repeat of the first picture is not a second one.
    assert_eq!(row.alternates, Vec::<String>::new());
    let details = row.details.unwrap();
    assert_eq!(details.images, [b, c]);
    assert_eq!(details.avatar, None);
    assert_eq!(details.author.as_deref(), Some("Liv"));
    assert_eq!(details.handle.as_deref(), Some("@liv.test"));
    assert_eq!(row.description.as_deref(), Some("Low tide"));

    let still = "https://video.bsky.app/watch/did%3Aplc%3Aliv/clip/thumbnail.jpg";
    assert_eq!(bluesky(&[still]).image_url.as_deref(), Some(still));
}

#[test]
fn a_bluesky_portrait_is_never_the_picture_of_a_post() {
    // Text, a shared link and a quoted post with a photo all offer this.
    let row = bluesky(&[PORTRAIT]);
    assert_eq!(avatar(&row), Some(PORTRAIT));
    assert_eq!((row.image_url, row.alternates), (None, vec![]));
    // An author who only shows posts to signed-in people has neither.
    let row = bluesky(&[]);
    assert_eq!((avatar(&row), row.image_url.as_deref()), (None, None));
    assert_eq!(row.status, PreviewStatus::Ready);
}

#[test]
fn a_bluesky_profile_has_a_portrait_and_no_banner() {
    let url = "https://bsky.app/profile/liv.test";
    let face = "https://cdn.bsky.app/img/avatar/plain/did:plc:liv/face";
    let page = |data: &str| {
        format!(
            r#"<meta property="og:type" content="profile">
            <meta property="og:title" content="Liv (@liv.test)">
            <meta property="og:description" content="Photographer">
            <meta property="og:image" content="https://cdn.bsky.app/img/banner/plain/did:plc:liv/sea">
            <script type="application/ld+json">{data}</script>"#
        )
    };
    let person = |image: &str| {
        format!(
            r#"{{"@type":"ProfilePage","mainEntity":{{"name":"Liv","alternateName":"@liv.test","image":"{image}"}}}}"#
        )
    };
    let named = (Some("Liv"), Some("@liv.test"));
    for (data, names, portrait) in [
        (person(face), named, Some(face)),
        (person("https://other.test/a"), named, None),
        ("not json".into(), (None, None), None),
    ] {
        let row = card(url, &page(&data), None);
        assert_eq!(avatar(&row), portrait);
        assert_eq!(row.description.as_deref(), Some("Photographer"));
        let details = row.details.unwrap();
        assert_eq!(details.kind.as_deref(), Some("profile"));
        assert_eq!(
            (details.author.as_deref(), details.handle.as_deref()),
            names
        );
        assert_eq!((row.image_url, row.alternates), (None, vec![]));
    }
}

#[test]
fn an_x_post_with_a_photo_keeps_its_text_without_a_picture() {
    let answer = r#"{"author_name":"Webb","author_url":"https://x.com/webb","type":"rich",
        "html":"<blockquote><p lang=\"en\">Sneak a peek <a href=\"https://t.co/Y7\">pic.twitter.com/Y7</a></p></blockquote>"}"#;
    let row = card(
        "https://x.com/webb/status/154",
        "<title>X</title>",
        Some(("https://publish.x.com/oembed", answer)),
    );
    assert_eq!(row.title.as_deref(), Some("Webb"));
    assert_eq!(
        row.description.as_deref(),
        Some("Sneak a peek pic.twitter.com/Y7")
    );
    assert_eq!((avatar(&row), row.image_url.as_deref()), (None, None));
}

/// Every Maps page has the same words. Only the picture differs.
fn maps(url: &str, center: &str, zoom: u8) -> NewLinkPreview {
    let page = format!(
        r#"<meta content="Google Maps" property="og:title">
        <meta content="https://maps.google.com/maps/api/staticmap?center={center}&amp;zoom={zoom}&amp;size=900x900&amp;key=k&amp;signature=s" property="og:image">
        <meta content="Find local businesses, view maps and get driving directions in Google Maps." property="og:description">
        <title> Google Maps </title>"#
    );
    card(url, &page, None)
}

#[test]
fn a_map_is_shown_only_when_it_is_the_view_the_link_opens() {
    let place = "https://www.google.com/maps/place/Bryggen";
    let route =
        "https://www.google.com/maps/dir/Hauptbahnhof/Studienzentrum/@52.49288,13.3066285,13z";
    let stops =
        "data=!4m18!4m17!1m5!2m2!1d13.369402!2d52.5250839!1m5!2m2!1d13.3058126!2d52.4688984";
    for (url, center, zoom, title, shown) in [
        (format!("{place}/@60.3975,5.3245,17z"), "60.3975%2C5.3245", 17, "Bryggen", true),
        (
            format!("{place}/@60.3975,5.3245,17z/data=!8m2!3d60.3976!4d5.3262"),
            "60.3975%2C5.3245",
            17,
            "Bryggen",
            true,
        ),
        // A country's own address, reached through a short link.
        (
            "https://www.google.co.uk/maps/place/Queen+Margaret/@55.8840854,-4.2978869,183m".into(),
            "55.8840854%2C-4.2978869",
            18,
            "Queen Margaret",
            true,
        ),
        // The area around the server that asked.
        (place.into(), "48.2%2C16.37", 11, "Bryggen", false),
        (
            format!("{place}/@60.3975,5.3245,17z"),
            "48.2%2C16.37",
            11,
            "Bryggen",
            false,
        ),
        // The place lies outside the view that was shared.
        (
            "https://www.google.com/maps/place/Polo/@43.715596,10.3948248,16z/data=!8m2!3d43.7205225!4d10.4072183".into(),
            "43.715596%2C10.3948248",
            16,
            "Polo",
            false,
        ),
        (
            format!("{route}/{stops}"),
            "52.49288%2C13.3066285",
            13,
            "Hauptbahnhof to Studienzentrum",
            true,
        ),
        (
            format!("{route}/{stops}!1m5!2m2!1d9.99!2d53.55"),
            "52.49288%2C13.3066285",
            13,
            "Hauptbahnhof to Studienzentrum",
            false,
        ),
    ] {
        let row = maps(&url, center, zoom);
        assert_eq!(row.title.as_deref(), Some(title), "{url}");
        assert_eq!(row.description, None, "{url}");
        assert_eq!(row.image_url.is_some(), shown, "{url}");
        assert_eq!(row.url, url);
    }
}

#[test]
fn a_maps_link_keeps_the_label_it_was_shared_with() {
    let site = "https://www.google.com/maps";
    let query = "?api=1&origin=Bryggen&destination=Fl%C3%B8ibanen&travelmode=walking";
    for (url, title, description) in [
        (
            format!("{site}/dir/{query}"),
            Some("Bryggen to Fløibanen"),
            Some("Walking directions"),
        ),
        (
            format!("{site}/dir//Fl%C3%B8ibanen/"),
            Some("Directions to Fløibanen"),
            None,
        ),
        (format!("{site}/dir/A/B/C/"), Some("A to C"), None),
        (format!("{site}/dir/A/"), None, None),
        (
            "https://maps.google.com/?saddr=A&daddr=B".into(),
            Some("A to B"),
            None,
        ),
        (
            "https://maps.google.com/?q=Bryggen".into(),
            Some("Bryggen"),
            None,
        ),
        // A dropped pin.
        (
            format!("{site}/search/60.3975,+5.3245?entry=tts"),
            Some("60.3975, 5.3245"),
            None,
        ),
        (format!("{site}/@60.3975,5.3245,15z"), None, None),
        ("https://www.google.com/search?q=Bryggen".into(), None, None),
        (
            "https://google.evil.test/maps/place/Bryggen".into(),
            None,
            None,
        ),
    ] {
        let row = maps(&url, "48.2%2C16.37", 11);
        assert_eq!(row.title.as_deref(), title, "{url}");
        assert_eq!(row.description.as_deref(), description, "{url}");
        assert_eq!(row.image_url, None, "{url}");
    }
}

#[test]
fn a_maps_page_with_its_own_title_keeps_its_photo_but_not_a_stray_map() {
    let url = "https://www.google.com/maps/place/Bryggen";
    let photo = "https://lh3.googleusercontent.com/p/bryggen";
    let stray = "https://maps.google.com/maps/api/staticmap?center=48.2,16.37&zoom=11&size=900x900";
    for (title, image, kept) in [
        ("Bryggen · Bergen", photo, true),
        ("Bryggen · Bergen", stray, false),
        (
            "Bryggen · Bergen",
            "https://maps.google.com/maps/api/staticmap",
            false,
        ),
        ("Google Maps", photo, false),
    ] {
        let page = format!(
            r#"<meta property="og:title" content="{title}">
            <meta property="og:image" content="{image}">
            <meta name="twitter:image" content="{image}?small">"#
        );
        let row = card(url, &page, None);
        assert_eq!(row.image_url.is_some(), kept, "{title} {image}");
        assert_eq!(!row.alternates.is_empty(), kept, "{title} {image}");
    }
}
