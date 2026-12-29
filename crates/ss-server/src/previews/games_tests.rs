//! Stores, Steam Community, itch.io and Modrinth as each served its pages to
//! the server in December 2026, cut down to the tags a preview reads.

use reqwest::Url;

use super::{
    super::games::{gone, systems},
    NewLinkPreview, PreviewStatus, provider_endpoint,
    provider_tests::card,
};

/// Title, author, kind and facts.
type Line<'a> = (Option<&'a str>, Option<&'a str>, &'a str, Vec<&'a str>);
fn line(row: &NewLinkPreview) -> Line<'_> {
    let details = row.details.as_ref().unwrap();
    (
        row.title.as_deref(),
        details.author.as_deref(),
        details.kind.as_deref().unwrap_or_default(),
        details.facts.iter().map(String::as_str).collect(),
    )
}

fn failed(row: &NewLinkPreview) -> bool {
    row.status == PreviewStatus::Failed && row.title.is_none()
}

fn steam_page(title: &str, about: &str, body: &str) -> String {
    format!(
        r#"<title>{title}</title><meta property="og:type" content="website">
        <meta property="og:title" content="{title}"><meta property="og:description" content="{about}">
        <meta property="og:image" content="https://shared.akamai.steamstatic.com/a/capsule_616x353.jpg?t=1">
        {body}"#
    )
}

const STORE: &str = "https://store.steampowered.com";
const MAKER: &str = r#"<div class="summary column" id="developers_list">
    <a href="https://store.steampowered.com/developer/x">North Pier Games</a></div>
    <a href="https://store.steampowered.com/publisher/y">Quay Publishing</a>"#;

#[test]
fn a_steam_game_has_its_own_name_and_no_sale() {
    let body = format!(
        r#"<div id="appHubAppName" class="apphub_AppName" role="heading">The Silent Fjord</div>{MAKER}
        <div class="game_area_purchase_platform"><span class="platform_img mac"></span></div>
        <div class="game_area_sys_req sysreq_content active" data-os="linux"></div>
        <div class="game_area_sys_req sysreq_content" data-os="win"></div>
        <a class="game_area_dlc_row">Extra lamps</a><div class="discount_final_price">79,80 kr</div>"#
    );
    // Steam writes the sale in the language of the link.
    for title in [
        "Save 80% on The Silent Fjord on Steam",
        "Spar 80 % på The Silent Fjord i Steam",
        "The Silent Fjord on Steam",
    ] {
        let page = steam_page(title, "Who lit the last lamp?", &body);
        let row = card(&format!("{STORE}/app/620/?l=norwegian"), &page, None);
        let game = (
            Some("The Silent Fjord"),
            Some("North Pier Games"),
            "game",
            vec!["Windows, Linux"],
        );
        assert_eq!(line(&row), game);
        assert_eq!(row.description.as_deref(), Some("Who lit the last lamp?"));
        assert!(row.image_url.is_some());
    }
    // An age check has nothing but the tags for sharing.
    let page = steam_page("Save 5% on Save the Date on Steam", "", "");
    let row = card(&format!("{STORE}/app/7/"), &page, None);
    assert_eq!(line(&row), (Some("Save the Date"), None, "game", vec![]));
}

#[test]
fn steam_extras_and_bundles_say_what_they_are() {
    let page = |body: &str| steam_page("Save 40% on Lamps on Steam", "", body);
    let name = r#"<div class="apphub_AppName">Lamps</div>
        <div class="game_area_purchase_platform"><span class="platform_img win"></span><span class="platform_img mac"></span></div>
        <div class="game_area_purchase_platform"><span class="platform_img linux"></span></div>"#;
    for (path, body, facts) in [
        (
            "app/1/",
            format!(r#"{name}<div class="game_area_bubble game_area_dlc_bubble "></div>"#),
            vec!["DLC", "Windows, macOS"],
        ),
        (
            "app/1/",
            format!(r#"{name}<div class="game_area_soundtrack_bubble"></div>"#),
            vec!["Soundtrack", "Windows, macOS"],
        ),
        (
            "bundle/2/Lamps/",
            r#"<h2 class="pageheader">Lamps</h2><span class="platform_img win"></span>"#.into(),
            vec!["Bundle"],
        ),
        (
            "sub/3/",
            r#"<h2 class="pageheader">Lamps</h2>"#.into(),
            vec![],
        ),
    ] {
        let row = card(&format!("{STORE}/{path}"), &page(&body), None);
        assert_eq!(line(&row), (Some("Lamps"), None, "game", facts), "{path}");
    }
    // Other pages of the store keep their own words.
    let page = steam_page("The Silent Fjord - Steam News Hub", "", MAKER);
    let row = card(&format!("{STORE}/news/app/620"), &page, None);
    let news = (
        Some("The Silent Fjord - Steam News Hub"),
        None,
        "website",
        vec![],
    );
    assert_eq!(line(&row), news);
}

#[test]
fn a_store_that_shows_its_front_page_has_no_such_game() {
    for (shared, page, no_game) in [
        (
            "https://store.steampowered.com/app/9/",
            "https://store.steampowered.com/",
            true,
        ),
        (
            "https://s.team/a/9",
            "https://store.steampowered.com/",
            true,
        ),
        (
            "https://store.steampowered.com/",
            "https://store.steampowered.com/",
            false,
        ),
        (
            "https://s.team/a/620",
            "https://store.steampowered.com/app/620/Fjord/",
            false,
        ),
        (
            "https://www.gog.com/en/game/none",
            "https://www.gog.com/en/games",
            true,
        ),
        (
            "https://www.gog.com/game/a",
            "https://www.gog.com/en/game/a_goty",
            false,
        ),
        (
            "https://www.gog.com/en/games",
            "https://www.gog.com/en/games",
            false,
        ),
        ("https://example.org/game/a", "https://example.org/", false),
    ] {
        let url = |raw: &str| Url::parse(raw).unwrap();
        assert_eq!(gone(&url(shared), &url(page)), no_game, "{shared}");
    }
}

const COMMUNITY: &str = "https://steamcommunity.com";
const FILE: &str = "https://steamcommunity.com/sharedfiles/filedetails/?id=104";
const UGC: &str = "https://images.steamusercontent.com/ugc/1/A/";

fn maker(names: &[&str]) -> String {
    let blocks = names
        .iter()
        .map(|name| {
            format!(
                r#"<div class="friendBlock persona in-game"><div class="friendBlockContent">
                {name}<br><span class="friendSmallText">In-Game</span></div></div>"#
            )
        })
        .collect::<Vec<_>>()
        .concat();
    format!(
        r#"<div class="apphub_AppName ellipsis">The Silent Fjord</div>
        <div class="rightDetailsBlock"><div class="creatorsBlock">{blocks}</div></div>
        <!-- tagged users --><div class="friendBlockContent">Owen<br></div>"#
    )
}

#[test]
fn workshop_items_and_guides_name_their_maker_and_game() {
    let item = r#"<div class="workshopItemTitle">Wooden boats</div>"#;
    let guide = r#"<div class="workshopItemTitle">Wooden boats</div><div class="guideAuthors">By liv</div>"#;
    for (title, body, names, by, what) in [
        (
            "Steam Workshop::Wooden boats",
            item,
            vec!["fjordwalks"],
            "fjordwalks",
            "Workshop",
        ),
        (
            "Steam Workshop::Wooden boats",
            item,
            vec!["liv", "Jules", "Mina"],
            "liv and 2 others",
            "Workshop",
        ),
        (
            "Steam Community :: Guide :: Wooden boats",
            guide,
            vec!["liv"],
            "liv",
            "Guide",
        ),
        (
            "Steam-samfunnet :: Veiledning :: Wooden boats",
            guide,
            vec!["liv"],
            "liv",
            "Guide",
        ),
    ] {
        let page = steam_page(
            title,
            "Steam Workshop: The Silent Fjord. Boats that float.",
            &(maker(&names) + body),
        );
        let row = card(FILE, &page, None);
        let facts = vec![what, "The Silent Fjord"];
        assert_eq!(
            line(&row),
            (Some("Wooden boats"), Some(by), "game-item", facts)
        );
        assert_eq!(row.description.as_deref(), Some("Boats that float."));
    }
}

#[test]
fn screenshots_and_artwork_have_the_whole_picture() {
    let page = |name: &str| {
        let body = format!(
            r#"{}<a href="{UGC}?imw=5000&imh=5000&ima=fit&letterbox=false" target="_blank"><img id="ActualMedia" src="x"></a>
            <div class="workshopItemTitle">{name}</div>"#,
            maker(&["Alex"])
        );
        steam_page(
            "Steam Community :: Screenshot",
            "Steam Community: The Silent Fjord. ",
            &body,
        )
    };
    let row = card(FILE, &page(""), None);
    let shot = (
        Some("The Silent Fjord"),
        Some("Alex"),
        "game-picture",
        vec!["Screenshot"],
    );
    assert_eq!(line(&row), shot);
    assert_eq!(row.description, None);
    let whole = row.image_url.unwrap();
    assert!(whole.starts_with(&format!("{UGC}?imw=1600&")), "{whole}");
    // The small copy stands in when the large one can't be fetched.
    assert_eq!(row.alternates.len(), 1);

    let row = card(FILE, &page("The lighthouse"), None);
    let art = (
        Some("The lighthouse"),
        Some("Alex"),
        "game-picture",
        vec!["Artwork", "The Silent Fjord"],
    );
    assert_eq!(line(&row), art);
}

#[test]
fn a_steam_profile_has_a_portrait_and_a_missing_one_has_no_card() {
    let shared = "https://community.akamai.steamstatic.com/public/shared/images/responsive/steam_share_image.jpg";
    let face = "https://avatars.akamai.steamstatic.com/c5_full.jpg";
    let head = |title: &str| {
        format!(
            r#"<meta property="og:title" content="{title}"><meta property="og:image" content="{shared}">
            <meta name="twitter:image" content="{shared}">"#
        )
    };
    // The same for a private profile: name and portrait are public.
    let page = head("Steam Community :: julesplays")
        + &format!(
            r#"<img src="https://avatars.akamai.steamstatic.com/me_full.jpg">
            <div class="playerAvatar profile_header_size offline"><div class="profile_avatar_frame">
            <img src="https://shared.akamai.steamstatic.com/frame.png"></div><img srcset="{face}" ></div>
            <span class="actual_persona_name">julesplays</span>
            <div class="profile_private_info">This profile is private.</div>"#
        );
    for path in ["id/julesplays", "id/julesplays/", "profiles/7656"] {
        let row = card(&format!("{COMMUNITY}/{path}"), &page, None);
        let profile = (Some("julesplays"), None, "game-profile", vec!["Profile"]);
        assert_eq!(line(&row), profile, "{path}");
        assert_eq!(row.image_url.as_deref(), Some(face));
        assert_eq!(row.alternates.len(), 0);
    }
    let error = head("Steam Community :: Error");
    for path in [
        "id/nobody",
        "groups/nobody",
        "app/9",
        "sharedfiles/filedetails/?id=1",
        "x/y",
    ] {
        let row = card(&format!("{COMMUNITY}/{path}"), &error, None);
        assert!(failed(&row), "{path}");
    }
    let front = head("Steam Community");
    assert!(failed(&card(FILE, &front, None)));

    let row = card(
        &format!("{COMMUNITY}/groups/pier"),
        &head("Steam Community :: Group :: Pier players"),
        None,
    );
    assert_eq!(
        line(&row),
        (Some("Pier players"), None, "game-profile", vec!["Group"])
    );
    assert_eq!(row.image_url, None);
    let row = card(
        &format!("{COMMUNITY}/app/620"),
        &head("Steam Community :: The Silent Fjord"),
        None,
    );
    assert_eq!(
        line(&row),
        (
            Some("The Silent Fjord"),
            None,
            "game-item",
            vec!["Community hub"]
        )
    );
    let row = card(
        &format!("{COMMUNITY}/app/620/discussions/"),
        &head("Fjord Discussions :: Steam Community"),
        None,
    );
    assert_eq!(row.title.as_deref(), Some("Fjord Discussions"));
}

fn data(title: &str, about: &str, json: &str) -> String {
    format!(
        r#"<title>{title}</title><meta property="og:title" content="{title}">
        <meta property="og:description" content="{about}">
        <script type="application/ld+json">{json}</script>"#
    )
}

#[test]
fn stores_with_structured_data_show_the_game_and_not_the_offer() {
    let offer = r#""offers":[{"@type":"Offer","price":"173.50","priceCurrency":"NOK"}]"#;
    let by =
        |role: &str, name: &str| format!(r#""{role}":{{"@type":"Organization","name":"{name}"}}"#);
    let gog = format!(
        r#"{{"@type":["Product","VideoGame","SoftwareApplication"],"name":"Harbour Kart","description":"* Race around the quay.",
        "releaseDate":"2020-12-10",{},{},"operatingSystem":"Windows, macOS","gamePlatform":"PC",{offer}}}"#,
        by("author", "Liv Berg"),
        by("publisher", "Quay Publishing"),
    );
    let xbox = format!(
        r#"{{"@type":["Product","VideoGame"],"name":"Harbour Kart","datePublished":"2017-01-01",{},{},
        "operatingSystem":"Windows 10 version 18362.0 or higher","gamePlatform":["PC","XBOX One","XBOX Series X|S"],{offer}}}"#,
        by("creator", "Liv Berg"),
        by("publisher", "Quay Publishing"),
    );
    let nintendo = format!(
        r#"{{"@type":["VideoGame","Product"],"name":"Harbour Kart™","brand":null,"gamePlatform":"Nintendo Switch",{},{offer}}}"#,
        by("publisher", "Quay Publishing"),
    );
    for (url, title, about, json, seen, says) in [
        (
            "https://www.gog.com/en/game/harbour_kart",
            "Harbour Kart 70% off | GOG.COM",
            "* Race around",
            gog,
            (
                Some("Harbour Kart"),
                Some("Liv Berg"),
                "game",
                vec!["Windows, macOS"],
            ),
            Some("Race around the quay."),
        ),
        (
            "https://www.xbox.com/nb-NO/games/store/harbour-kart/9N",
            "Buy Harbour Kart | XBOX",
            "Race.",
            xbox,
            (
                Some("Harbour Kart"),
                Some("Liv Berg"),
                "game",
                vec!["PC, Xbox One, Xbox Series X|S"],
            ),
            Some("Race."),
        ),
        (
            "https://www.nintendo.com/us/store/products/harbour-kart-switch/",
            "Harbour Kart™ for Nintendo Switch - Nintendo Official Site",
            "Shop Harbour Kart™ for Nintendo Switch at Nintendo Store. See game details.",
            nintendo.clone(),
            (
                Some("Harbour Kart™"),
                Some("Quay Publishing"),
                "game",
                vec!["Nintendo Switch"],
            ),
            None,
        ),
        // Any other site keeps its own title, also without a price.
        (
            "https://games.example/harbour-kart",
            "Harbour Kart™ review",
            "A fine race.",
            nintendo,
            (
                Some("Harbour Kart™ review"),
                Some("Quay Publishing"),
                "game",
                vec!["Nintendo Switch"],
            ),
            Some("A fine race."),
        ),
    ] {
        let row = card(url, &data(title, about, &json), None);
        assert_eq!(line(&row), seen, "{url}");
        assert_eq!(row.description.as_deref(), says, "{url}");
        assert_eq!(row.details.unwrap().published, None, "{url}");
    }
}

#[test]
fn a_game_without_systems_never_shows_a_price_instead() {
    let page = data(
        "Harbour Kart",
        "",
        r#"{"@type":"VideoGame","name":"Harbour Kart"}"#,
    ) + r#"<meta property="product:price:amount" content="9.99"><meta property="product:price:currency" content="USD">"#;
    let row = card("https://games.example/harbour-kart", &page, None);
    assert_eq!(line(&row), (Some("Harbour Kart"), None, "game", vec![]));
}

#[test]
fn the_european_nintendo_site_names_the_game_in_its_title_only() {
    let page = |title: &str| {
        format!(r#"<title>{title}</title><meta property="og:title" content="Explore the quay">"#)
    };
    let url = "https://www.nintendo.com/de-de/Spiele/Harbour-Kart-1.html";
    for (title, seen) in [
        (
            "Harbour Kart | Nintendo Switch-Spiele | Spiele | Nintendo DE",
            ("Harbour Kart", vec!["Nintendo Switch"]),
        ),
        (
            "Harbour Kart | Nintendo Switch 2 games | Games | Nintendo UK",
            ("Harbour Kart", vec!["Nintendo Switch 2"]),
        ),
    ] {
        let row = card(url, &page(title), None);
        assert_eq!(line(&row), (Some(seen.0), None, "game", seen.1));
    }
    let row = card(url, &page("News | Nintendo UK"), None);
    assert_eq!(row.title.as_deref(), Some("Explore the quay"));
}

#[test]
fn playstation_games_have_the_systems_of_the_first_edition() {
    let tags = r#"<span data-qa="mfe-game-title#productTag0">PS4</span><span data-qa="mfe-game-title#productTag1">PS5</span>
        <span data-qa="mfe-game-title#productTag2">Standard Edition</span>
        <span data-qa="mfeUpsell#productEdition1#productTag0">PS3</span>"#;
    let offer = r#"<script type="application/ld+json">{"@type":"Product","name":"Harbour Kart","offers":{"price":29.39,"priceCurrency":"USD"}}</script>"#;
    let store = format!(
        r#"<title>Harbour Kart</title>{offer}<div data-qa="mfe-game-title#publisher">Quay Publishing</div>{tags}"#
    );
    let site = format!(
        r#"<title>Harbour Kart - PS5- und PS4-Spiele</title><meta name="name" content="Harbour Kart">
        <meta name="publisher" content="Quay Publishing">{offer}{tags}"#
    );
    for (url, page) in [
        ("https://store.playstation.com/en-us/concept/1", &store),
        ("https://store.playstation.com/en-us/product/UP1", &store),
        (
            "https://www.playstation.com/de-de/games/harbour-kart/",
            &site,
        ),
    ] {
        let row = card(url, page, None);
        let game = (
            Some("Harbour Kart"),
            Some("Quay Publishing"),
            "game",
            vec!["PS4, PS5"],
        );
        assert_eq!(line(&row), game, "{url}");
    }
    // The store answers a missing game with a page without a name.
    let row = card(
        "https://store.playstation.com/en-us/concept/9",
        "<title></title>",
        None,
    );
    assert!(failed(&row));
}

#[test]
fn itch_pages_split_the_name_from_its_maker() {
    let page = |title: &str, path: &str, name: &str, systems: &str| {
        format!(
            r#"<title>{title}</title><meta name="itch:path" content="{path}">
            <meta name="twitter:title" content="{title}"><meta property="og:site_name" content="itch.io">
            <link rel="icon" href="https://img.itch.zone/game.png">{name}
            <tr><td>Platforms</td><td>{systems}</td></tr><tr><td>Author</td><td><a>liv</a></td></tr>"#
        )
    };
    let url = "https://liv-makes.itch.io/lamp-editor";
    let systems = r#"<a href="/w">Windows</a>, <a href="/m">macOS</a>, <a href="/l">Linux</a>"#;
    let row = card(
        url,
        &page("Lamp Editor by liv-makes", "games/1", "", systems),
        None,
    );
    let tool = (
        Some("Lamp Editor"),
        Some("liv-makes"),
        "game",
        vec!["Windows, macOS, Linux"],
    );
    assert_eq!(line(&row), tool);
    // The icon belongs to the game, and would stand beside the site's name.
    assert_eq!(row.details.unwrap().icon, None);
    let name = r#"<h1 class="game_title" itemprop="name">Down</h1>"#;
    let web = r#"<a href="/html5">HTML5</a>"#;
    let row = card(
        url,
        &page("Down by Made by Bob", "games/2", name, web),
        None,
    );
    let game = (Some("Down"), Some("Made by Bob"), "game", vec!["Browser"]);
    assert_eq!(line(&row), game);
    let row = card(
        "https://liv.itch.io/",
        &page("Songs by liv", "users/3", "", ""),
        None,
    );
    assert_eq!(row.title.as_deref(), Some("Songs by liv"));
}

const API: &str = "https://api.modrinth.com/v2/project/";

fn modrinth(path: &str, title: &str, answer: Option<&str>) -> NewLinkPreview {
    let page = format!(
        r#"<meta property="og:site_name" content="Modrinth"><meta property="og:type" content="website">
        <meta property="og:title" content="{title}"><meta property="og:description" content="View and download 308 versions.">
        <meta property="og:image" content="https://cdn.modrinth.com/data/A/1_96.webp">"#
    );
    let url = format!("https://modrinth.com/{path}");
    let from = format!("{API}clear-water");
    card(&url, &page, answer.map(|answer| (from.as_str(), answer)))
}

#[test]
fn a_mod_says_what_it_is_for_and_what_loads_it() {
    let answer = r#"{"title":"Clear Water","description":"See the seabed.","project_type":"mod",
        "loaders":["datapack","fabric","neoforge"],"icon_url":"https://cdn.modrinth.com/data/A/1_96.webp",
        "raw_icon_url":"https://cdn.modrinth.com/data/A/icon.png","downloads":612383}"#;
    let seen = |facts| (Some("Clear Water"), None, "game-mod", facts);
    let row = modrinth(
        "mod/clear-water",
        "Clear Water - Minecraft Mod",
        Some(answer),
    );
    assert_eq!(line(&row), seen(vec!["Minecraft mod", "Fabric, NeoForge"]));
    assert_eq!(row.description.as_deref(), Some("See the seabed."));
    let icon = "https://cdn.modrinth.com/data/A/icon.png";
    assert_eq!(row.image_url.as_deref(), Some(icon));
    assert_eq!(
        row.alternates,
        ["https://cdn.modrinth.com/data/A/1_96.webp"]
    );

    // The page knows more kinds than the answer.
    let row = modrinth(
        "plugin/clear-water",
        "Clear Water - Minecraft Plugin",
        Some(answer),
    );
    assert_eq!(
        line(&row),
        seen(vec!["Minecraft plugin", "Fabric, NeoForge"])
    );
    // The page of one version, and the list of all of them.
    let row = modrinth(
        "mod/clear-water/version/1.4-fabric",
        "1.4-fabric - Clear Water",
        Some(answer),
    );
    assert_eq!(line(&row), seen(vec!["Minecraft mod", "1.4-fabric"]));
    let row = modrinth(
        "mod/clear-water/versions",
        "Clear Water - Versions",
        Some(answer),
    );
    assert_eq!(line(&row), seen(vec!["Minecraft mod", "Fabric, NeoForge"]));
    // Without the answer.
    let title = "Clear Water - Minecraft Resource Pack";
    let row = modrinth("resourcepack/clear-water", title, None);
    assert_eq!(line(&row), seen(vec!["Minecraft resource pack"]));
    // Nothing loads a resource pack.
    let pack = r#"{"title":"Clear Water","project_type":"resourcepack","loaders":["minecraft"]}"#;
    let row = modrinth("resourcepack/clear-water", title, Some(pack));
    assert_eq!(line(&row), seen(vec!["Minecraft resource pack"]));

    for title in ["Modrinth", "Project not found"] {
        assert!(
            failed(&modrinth("organization/pier", title, None)),
            "{title}"
        );
    }
    let row = modrinth("user/liv", "liv - Modrinth", None);
    assert_eq!(
        line(&row),
        (Some("liv"), None, "game-profile", vec!["Profile"])
    );
}

#[test]
fn only_the_name_of_a_public_project_is_sent_to_modrinth() {
    for (url, asked) in [
        (
            "https://modrinth.com/mod/sodium?ref=secret#x",
            Some("sodium"),
        ),
        (
            "https://modrinth.com/mod/sodium/version/1.2",
            Some("sodium"),
        ),
        ("https://www.modrinth.com/datapack/tides", Some("tides")),
        ("https://modrinth.com/user/liv", None),
        ("https://modrinth.com/mod/", None),
        ("https://modrinth.com/mod/a%2Fb", None),
        ("https://modrinth.com/mod/%2e%2e", None),
        ("https://modrinth.com.evil.test/mod/sodium", None),
    ] {
        let endpoint = provider_endpoint(&Url::parse(url).unwrap());
        let asked = asked.map(|id| format!("{API}{id}"));
        assert_eq!(endpoint, asked, "{url}");
    }
}

#[test]
fn a_long_list_of_systems_ends_in_a_count() {
    let read = |json: &str| systems(&serde_json::from_str(json).unwrap());
    let many = r#"{"gamePlatform":["PC","PlayStation 5","PlayStation 4","Xbox Series X|S","Xbox One","Nintendo Switch"]}"#;
    let line = "PC, PlayStation 5, PlayStation 4 and 3 more";
    assert_eq!(read(many).as_deref(), Some(line));
    let twice = r#"{"operatingSystem":["Windows","Windows"],"gamePlatform":"http://schema.org/X"}"#;
    assert_eq!(read(twice).as_deref(), Some("Windows"));
    assert_eq!(read(r#"{"gamePlatform":"http://schema.org/X"}"#), None);
    assert_eq!(read("{}"), None);
}

#[test]
fn a_page_with_thousands_of_systems_is_not_read_to_the_end() {
    let names = (0..5_000)
        .map(|n| format!("System {n}"))
        .collect::<Vec<_>>();
    let line = systems(&serde_json::json!({ "gamePlatform": names })).unwrap();
    let shown = line.matches("System").count();
    assert!(
        line.ends_with(&format!(" and {} more", 32 - shown)),
        "{line}"
    );
}
