//! Maps, documents, code, papers and events as each provider served them to
//! the server in December 2026, cut down to the tags a preview reads.

use super::{NewLinkPreview, provider_tests::card};

fn shown(row: &NewLinkPreview) -> (Option<&str>, Option<&str>) {
    (row.title.as_deref(), row.description.as_deref())
}

fn kind(row: &NewLinkPreview) -> Option<&str> {
    row.details.as_ref()?.kind.as_deref()
}

const SNAPSHOT: &str = "https://snapshot.apple-mapkit.com/api/v1/snapshot";

fn apple(query: &str, title: &str, about: &str, map: &str) -> NewLinkPreview {
    let page = format!(
        r#"<meta property="og:title" content="{title}">
        <meta property="og:description" content="{about}">
        <meta property="og:image" content="{SNAPSHOT}?{map}&amp;size=450x300&amp;signature=s">"#
    );
    card(&format!("https://maps.apple.com/{query}"), &page, None)
}

fn marks(points: &[&str]) -> String {
    let list = points
        .iter()
        .map(|point| format!("%7B%22point%22%3A%22{point}%22%7D"))
        .collect::<Vec<_>>();
    format!("annotations=%5B{}%5D", list.join("%2C"))
}

#[test]
fn an_apple_map_is_shown_only_when_it_has_the_place_on_it() {
    let words = "View details about Eiffel Tower in Paris, France on Apple Maps. Address, driving directions, images, nearby attractions and more.";
    let tower = marks(&["48.85826%2C2.2945"]);
    let around = "center=58.97,5.75&amp;span=0.05,0.05";
    for (query, map, seen) in [
        (
            "place?name=Eiffel+Tower&coordinate=48.858260,2.294500",
            format!("center=48.85826,2.2945&amp;spn=0.009,0.013&amp;{tower}"),
            true,
        ),
        ("?q=Eiffel+Tower&ll=48.858260,2.294500", tower.clone(), true),
        // Known by its identifier alone.
        ("place?place-id=H2710", tower.clone(), true),
        // Another place than the address says.
        ("place?coordinate=60.3975,5.3245", tower.clone(), false),
        // The area around the server that asked.
        ("search?query=Eiffel+Tower", around.into(), false),
        (
            "search?query=Eiffel+Tower&near=58.98,5.74",
            around.into(),
            true,
        ),
        (
            "search?query=Eiffel+Tower&near=60.3975,5.3245",
            around.into(),
            false,
        ),
    ] {
        let row = apple(query, "Eiffel Tower", words, &map);
        let place = (Some("Eiffel Tower"), Some("Paris, France"));
        assert_eq!(shown(&row), place, "{query}");
        assert_eq!(row.image_url.is_some(), seen, "{query}");
    }
    // A picture from anywhere else is not a map of the place.
    let page = r#"<meta property="og:title" content="Eiffel Tower">
        <meta property="og:image" content="https://maps.apple.com/logo.png">"#;
    let row = card("https://maps.apple.com/place?place-id=H2710", page, None);
    assert_eq!(row.image_url, None);
}

#[test]
fn apple_routes_pins_and_searches_are_named_by_their_address() {
    let common = "Find local businesses, get place recommendations, view maps and get driving directions on Apple Maps.";
    let route = marks(&["60.397%2C5.322", "60.3964%2C5.3286"]);
    let row = apple(
        "directions?source=Bryggen,+Bergen&destination=Fl%C3%B8ibanen&mode=walking",
        "Apple Maps",
        "Bergen",
        &format!("center=auto&amp;{route}"),
    );
    let expected = (
        Some("Bryggen, Bergen to Fløibanen"),
        Some("Walking directions"),
    );
    assert_eq!(shown(&row), expected);
    assert_eq!(kind(&row), Some("directions"));
    assert!(row.image_url.is_some());
    for (query, title, about, expected) in [
        (
            "?daddr=32.8894%2C-117.2519",
            "Apple Maps",
            "2800 Torrey Pines Scenic Dr",
            (
                Some("Directions to 32.8894, -117.2519"),
                Some("2800 Torrey Pines Scenic Dr"),
            ),
        ),
        (
            "?daddr=Fl%C3%B8ibanen",
            "Apple Maps",
            "Bergen",
            (Some("Directions to Fløibanen"), None),
        ),
        (
            "search?query=coffee",
            "🔎 coffee",
            common,
            (Some("coffee"), None),
        ),
        (
            "frame?center=60.3975%2C5.3245&z=16",
            "Bryggestredet 8",
            common,
            (Some("Bryggestredet 8"), Some("60.3975, 5.3245")),
        ),
        (
            "?ll=60.3975,5.3245",
            "Apple Maps",
            common,
            (Some("60.3975, 5.3245"), None),
        ),
        (
            "place?address=1%20Great%20George%20Street,%20London&coordinate=51.5,-0.12875",
            "1 Great George Street",
            common,
            (
                Some("1 Great George Street"),
                Some("1 Great George Street, London"),
            ),
        ),
        ("", "Apple Maps", common, (None, None)),
    ] {
        let row = apple(query, title, about, "center=58.97,5.75&amp;span=0.05,0.05");
        assert_eq!(shown(&row), expected, "{query}");
        assert_eq!(row.image_url, None, "{query}");
    }
}

fn osm(path: &str, title: &str, more: &str) -> NewLinkPreview {
    let page = format!(
        r#"<meta property="og:title" content="{title}">
        <meta property="og:description" content="OpenStreetMap is a map of the world">
        <meta property="og:image" content="https://www.openstreetmap.org/assets/osm_logo_256.png">
        {more}"#
    );
    card(
        &format!("https://www.openstreetmap.org/{path}"),
        &page,
        None,
    )
}

#[test]
fn openstreetmap_gives_names_and_positions_but_no_picture() {
    let site = "OpenStreetMap";
    let point = r#"<a href="/#map=18/51.5/-0.1"><span class="latitude">51.5074456</span>, <span class="longitude">-0.1277653</span></a>"#;
    for (path, title, more, expected) in [
        (
            "node/107775",
            "Node: \u{202a}London\u{202c} (\u{202a}107775\u{202c})",
            point,
            (Some("London"), Some("51.50745, -0.12777")),
        ),
        (
            "way/5013364",
            "Way: Tour: Eiffel (5013364)",
            "",
            (Some("Tour: Eiffel"), None),
        ),
        ("way/28", "Way: 28", "", (Some("Way 28"), None)),
        (
            "?mlat=60.3975&mlon=5.3245#map=16/60.4/5.3",
            site,
            "",
            (Some("60.3975, 5.3245"), None),
        ),
        (
            "#map=16/60.3975/5.3245&layers=T",
            site,
            "",
            (Some("60.3975, 5.3245"), None),
        ),
        (
            "search?query=Bryggen%20Bergen",
            site,
            "",
            (Some("Bryggen Bergen"), None),
        ),
        (
            "directions?engine=fossgis_osrm_foot&route=60.3975%2C5.3245%3B60.3964%2C5.3286",
            site,
            "",
            (
                Some("60.3975, 5.3245 to 60.3964, 5.3286"),
                Some("Walking directions"),
            ),
        ),
        (
            "directions?from=Bryggen&to=Vågen",
            site,
            "",
            (Some("Bryggen to Vågen"), None),
        ),
        ("directions?route=60.3975,5.3245", site, "", (None, None)),
    ] {
        let row = osm(path, title, more);
        assert_eq!(shown(&row), expected, "{path}");
        assert_eq!((&row.image_url, row.alternates.len()), (&None, 0), "{path}");
    }
    // The front page is about the site, whose logo is right.
    assert!(osm("", site, "").image_url.is_some());
}
