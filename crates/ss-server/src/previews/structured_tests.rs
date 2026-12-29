//! Which of the things on a page its card is about, and their facts. The
//! pages follow what real sites served in December 2026.

use reqwest::Url;
use serde_json::{Value, json};

use super::{cents, duration};
use crate::previews::{parse::Card, parse_html};

const PAGE: &str = "https://www.example.org/items/one";

fn script(data: &Value) -> String {
    format!(r#"<script type="application/ld+json">{data}</script>"#)
}

fn at(url: &str, tags: &str, things: &[Value]) -> Card {
    let scripts = things.iter().map(script).collect::<String>();
    parse_html(&format!("{tags}{scripts}"), &Url::parse(url).unwrap())
}

fn page(tags: &str, things: &[Value]) -> Card {
    at(PAGE, tags, things)
}

fn title(text: &str) -> String {
    format!(r#"<meta property="og:title" content="{text}">"#)
}

/// The facts on a page about a single thing.
fn facts(thing: Value) -> Vec<String> {
    page(&title("One"), &[thing]).details.facts
}

#[test]
fn a_clip_or_a_sidebar_never_replaces_what_the_page_is_about() {
    let article = json!({"@type": "ReportageNewsArticle", "url": PAGE, "headline": "Black hole seen",
        "datePublished": "2019-04-10T13:07:31Z", "author": [{"name": "Liv"}, {"name": "Ola"}]});
    let clip = json!({"@type": "VideoObject", "contentUrl": PAGE, "name": "A dream come true",
        "duration": "PT1M29S", "author": {"name": "Studio"}});
    let recipe = json!({"@type": "Recipe", "@id": format!("{PAGE}#Recipe"), "name": "Black hole seen",
        "totalTime": "PT40M", "recipeYield": 4});
    for things in [
        vec![article.clone(), clip.clone()],
        vec![clip.clone(), article.clone()],
        vec![json!({"@graph": [clip.clone(), article.clone()]})],
        vec![
            clip.clone(),
            json!({"@type": "WebPage", "mainEntity": article.clone()}),
        ],
    ] {
        let details = page(&title("Black hole seen - News"), &things).details;
        assert_eq!(details.kind.as_deref(), Some("article"));
        assert_eq!(details.author.as_deref(), Some("Liv and Ola"));
        assert_eq!(details.published.as_deref(), Some("2019-04-10T13:07:31Z"));
        assert_eq!(details.duration, None);
    }
    // An article about a recipe is a recipe.
    let details = page(&title("Black hole seen"), &[article, clip.clone(), recipe]).details;
    assert_eq!(details.kind.as_deref(), Some("recipe"));
    assert_eq!(details.facts, ["40 min", "Serves 4"]);
    // The clip alone does not turn an article into a video.
    let tags = title("Black hole seen") + r#"<meta property="og:type" content="article">"#;
    let details = page(&tags, &[clip]).details;
    assert_eq!(
        (details.kind.as_deref(), details.duration),
        (Some("article"), None)
    );
}

#[test]
fn one_of_many_is_left_out_unless_it_matches() {
    let product = |name: &str| json!({"@type": "Product", "name": name, "offers": {"price": 10, "priceCurrency": "EUR"}});
    let list = [product("Lamp"), product("Chair")];
    let card = page(&title("Everything on sale"), &list);
    assert_eq!((card.details.kind, card.details.facts), (None, vec![]));
    let card = page(&title("Chair | Shop"), &list);
    assert_eq!(card.details.facts, ["EUR 10"]);
    // The front page of a shop is not its featured product.
    let front = at("https://shop.example/", &title("The Shop"), &list[..1]);
    assert_eq!(front.details.kind, None);
    let one = page(&title("Buy our best seat"), &list[1..]);
    assert_eq!(one.details.kind.as_deref(), Some("product"));
    // The address of the site says nothing about the page.
    let site = json!({"@type": "Product", "name": "Chair", "url": "https://www.example.org/"});
    let card = page(&title("On sale"), &[site, product("Lamp")]);
    assert_eq!(card.details.kind, None);
}

#[test]
fn broken_and_hidden_blocks_are_read_when_they_can_be() {
    let url = Url::parse(PAGE).unwrap();
    let read = |data: &str| {
        let html =
            format!(r#"<title>Up</title><script type="application/ld+json">{data}</script>"#);
        parse_html(&html, &url).details.kind
    };
    let movie = r#"{"@type":"http://schema.org/Movie","name":"Up"}"#;
    let kind = Some("movie".to_owned());
    assert_eq!(read(movie), kind);
    assert_eq!(
        read(&format!("\n/* <![CDATA[ */\n{movie}\n/* ]]> */\n")),
        kind
    );
    assert_eq!(read(&format!("//<![CDATA[\n{movie}\n//]]>")), kind);
    assert_eq!(
        read("{\"@type\":\"Movie\",\"name\":\"Up\",\"description\":\"a\nb\"}"),
        kind
    );
    for data in [
        "",
        "{",
        "[[[[[[]]]]]]",
        "null",
        r#"{"@type":7,"name":"Up"}"#,
        r#"{"@type":"Movie"}"#,
    ] {
        assert_eq!(read(data), None, "{data}");
    }
    let nested = format!("{}{movie}{}", "[".repeat(40), "]".repeat(40));
    assert_eq!(read(&nested), None);
    let long = format!("{movie}{}", " ".repeat(super::MAX_BLOCK));
    assert_eq!(read(&long), None);
}

#[test]
fn recipes_say_how_long_and_for_how_many() {
    for (thing, wanted) in [
        (
            json!({"totalTime": "PT90M", "recipeYield": "4"}),
            vec!["1 h 30 min", "Serves 4"],
        ),
        (
            json!({"totalTime": "P0DT2H", "recipeYield": ["6", "6 servings"]}),
            vec!["2 h", "Serves 6"],
        ),
        (
            json!({"prepTime": "PT10M", "cookTime": "PT20M", "recipeYield": "4-6 servings"}),
            vec!["30 min", "Serves 4-6"],
        ),
        (
            json!({"totalTime": "PT0S", "recipeYield": "Makes 12 pancakes"}),
            vec!["Makes 12 pancakes"],
        ),
        (json!({"totalTime": "soon", "recipeYield": 0}), vec![]),
        (json!({"totalTime": "P400DT1H"}), vec![]),
    ] {
        let mut thing = thing;
        thing["@type"] = json!("Recipe");
        thing["name"] = json!("One");
        assert_eq!(facts(thing.clone()), wanted, "{thing}");
    }
}

#[test]
fn products_have_a_price_only_when_it_is_certain() {
    let offers = |offers: Value| {
        facts(json!({"@type": "Product", "name": "One", "brand": {"name": "Fjell"}, "offers": offers}))
            .into_iter()
            .skip(1)
            .collect::<Vec<_>>()
    };
    for (offer, wanted) in [
        (json!({"price": 699, "priceCurrency": "NOK"}), "NOK 699"),
        (
            json!({"price": "1,299.50", "priceCurrency": "USD"}),
            "USD 1299.50",
        ),
        (json!({"price": 12.5, "priceCurrency": "EUR"}), "EUR 12.50"),
        (
            json!({"priceSpecification": [{"price": "9.00", "priceCurrency": "GBP"}]}),
            "GBP 9",
        ),
        (
            json!({"@type": "AggregateOffer", "lowPrice": 5, "highPrice": 9, "priceCurrency": "NOK"}),
            "From NOK 5",
        ),
        (
            json!([{"price": 20, "priceCurrency": "NOK"}, {"price": 15, "priceCurrency": "NOK"}]),
            "From NOK 15",
        ),
    ] {
        assert_eq!(offers(offer.clone()), [wanted], "{offer}");
    }
    for offer in [
        json!({"price": 0, "priceCurrency": "NOK"}),
        json!({"price": "Call us", "priceCurrency": "NOK"}),
        json!({"price": "1.299,00", "priceCurrency": "NOK"}),
        json!({"price": -5, "priceCurrency": "NOK"}),
        json!({"price": 5}),
        json!({"price": 5, "priceCurrency": "kr"}),
        json!([{"price": 20, "priceCurrency": "NOK"}, {"price": 2, "priceCurrency": "EUR"}]),
    ] {
        assert_eq!(offers(offer.clone()), Vec::<String>::new(), "{offer}");
    }
    assert_eq!(cents(&json!("0.999")), Some(99));
    // The page's own tags are enough, and a brand in the title isn't repeated.
    let tags = title("One")
        + r#"<meta property="product:price:amount" content="149.00"><meta property="product:price:currency" content="NOK">"#;
    assert_eq!(page(&tags, &[]).details.facts, ["NOK 149"]);
    let named = json!({"@type": "Product", "name": "One Fjell bag", "brand": "Fjell"});
    assert_eq!(facts(named), Vec::<String>::new());
}

#[test]
fn books_films_and_events_have_their_own_facts() {
    let book = page(
        &title("The Hobbit"),
        &[
            json!({"@type": ["Product", "Book"], "name": "The Hobbit", "numberOfPages": "366",
            "datePublished": "1937-09-21", "author": [{"name": "J.R.R. Tolkien"}]}),
        ],
    )
    .details;
    assert_eq!(book.kind.as_deref(), Some("book"));
    assert_eq!(book.author.as_deref(), Some("J.R.R. Tolkien"));
    assert_eq!(book.facts, ["1937", "366 pages"]);
    let film = |name: &str| {
        page(
            &title(name),
            &[json!({"@type": "Movie", "name": name, "director": [{"name": "Bong Joon Ho"}],
                "genre": ["Comedy", "Drama"], "duration": "PT2H13M", "datePublished": "2019-05-30"})],
        )
        .details
    };
    assert_eq!(film("Parasite").facts, ["2019", "Comedy", "2 h 13 min"]);
    assert_eq!(film("Parasite (2019)").facts, ["Comedy", "2 h 13 min"]);
    let listed = json!({"@type": "Movie", "name": "Up", "datePublished": "2009"});
    let shown = page(&title("Up (2009)"), &[listed]).details;
    assert_eq!(shown.facts, Vec::<String>::new());
    assert_eq!(film("Parasite").author.as_deref(), Some("Bong Joon Ho"));
    assert_eq!(film("Parasite").duration, None);

    let event = |more: Value| {
        let mut event = json!({"@type": "MusicEvent", "name": "One",
            "startDate": "2027-06-12T20:00:00+02:00", "location": {"@type": "Place", "name": "Bergenhus"}});
        for (key, value) in more.as_object().unwrap() {
            event[key] = value.clone();
        }
        let details = page(&title("One"), &[event]).details;
        (details.starts, details.facts)
    };
    let starts = Some("2027-06-12T20:00:00+02:00".to_owned());
    assert_eq!(event(json!({})), (starts.clone(), vec!["Bergenhus".into()]));
    let gone = json!({"eventStatus": "https://schema.org/EventCancelled", "location": [{"@type": "VirtualLocation"}]});
    assert_eq!(
        event(gone),
        (starts, vec!["Cancelled".into(), "Online".into()])
    );
    for (date, kept) in [
        ("2027-06-12", true),
        ("12 June", false),
        ("2027-06-12 at 8", false),
    ] {
        assert_eq!(
            event(json!({"startDate": date})).0.is_some(),
            kept,
            "{date}"
        );
    }
}

#[test]
fn bylines_are_names() {
    let author = |tags: &str| page(tags, &[]).details.author;
    let meta = |name: &str, value: &str| format!(r#"<meta name="{name}" content="{value}">"#);
    assert_eq!(
        author(&meta("author", "By Liv Strand")).as_deref(),
        Some("Liv Strand")
    );
    assert_eq!(
        author(&meta("article:author", "https://social.test/liv")),
        None
    );
    let papers = ["Vaswani, Ashish", "Shazeer, Noam", "Parmar, Niki"]
        .map(|name| meta("citation_author", name))
        .concat();
    assert_eq!(
        author(&papers).as_deref(),
        Some("Ashish Vaswani and 2 others")
    );
    // The site itself is no byline.
    let own = meta("author", "Example") + r#"<meta property="og:site_name" content="Example">"#;
    assert_eq!(author(&own), None);
}

#[test]
fn text_encoded_twice_is_readable() {
    let tags = title("Say &amp;quot;hi&amp;quot;")
        + r#"<meta property="og:description" content="Soul,&amp;nbsp;2007 &amp; &lt;a href=x&gt;on&lt;/a&gt;">"#;
    let card = page(&tags, &[]);
    assert_eq!(card.title.as_deref(), Some("Say \"hi\""));
    assert_eq!(card.description.as_deref(), Some("Soul, 2007 & on"));
    let thing = json!({"@type": "Place", "name": "One", "image": "/one.jpg?a=1&amp;b=2"});
    let picture = page(&title("One"), &[thing]).image;
    assert_eq!(
        picture.as_deref(),
        Some("https://www.example.org/one.jpg?a=1&b=2")
    );
}

#[test]
fn the_icon_is_one_the_server_can_draw() {
    let icon = |tags: &str| page(tags, &[]).details.icon;
    let link = |rel: &str, sizes: &str, href: &str| {
        format!(r#"<link rel="{rel}" sizes="{sizes}" href="{href}">"#)
    };
    let small = link("icon", "16x16", "/16.png");
    let medium = link("shortcut icon", "32x32", "/32.png");
    let large = link("icon", "512x512", "/512.png");
    let touch = link("apple-touch-icon", "", "/touch.png");
    let at = |name: &str| Some(format!("https://www.example.org/{name}.png"));
    assert_eq!(icon(&(small.clone() + &medium)), at("32"));
    assert_eq!(icon(&(medium.clone() + &small)), at("32"));
    assert_eq!(icon(&(large + &touch + &small)), at("touch"));
    assert_eq!(
        icon(&(link("icon", "16x16 64x64", "/64.png") + &touch)),
        at("64")
    );
    for tags in [
        link("icon", "any", "/a.svg"),
        link("icon", "48x48", "/favicon.ico?v=2"),
        link("mask-icon", "", "/mask.png"),
        link("stylesheet", "", "/a.png"),
        link("icon", "32x32", "data:image/png;base64,AAAA"),
        r#"<link rel="icon" type="image/svg+xml" href="/logo">"#.into(),
        r#"<link rel="icon">"#.into(),
        link("icon", "32x32", ""),
    ] {
        assert_eq!(icon(&tags), None, "{tags}");
    }
}

#[test]
fn a_title_does_not_repeat_the_site() {
    let shown = |name: &str| {
        let tags = title(name) + r#"<meta property="og:site_name" content="Good Food">"#;
        page(&tags, &[]).title.unwrap()
    };
    assert_eq!(shown("Easy pancakes | Good Food"), "Easy pancakes");
    assert_eq!(shown("Good Food"), "Good Food");
    assert_eq!(shown("Why I like Good Food"), "Why I like Good Food");
}

#[test]
fn durations_are_seconds_or_iso_8601() {
    for (raw, seconds) in [
        ("89", Some(89)),
        ("PT1M29.5S", Some(89)),
        ("P1DT1H", Some(90_000)),
        ("P2W", None),
        ("PT", None),
        ("1:29", None),
        ("PT99999999999H", None),
        ("P99999999DT1H", None),
    ] {
        assert_eq!(duration(raw), seconds, "{raw}");
    }
}
