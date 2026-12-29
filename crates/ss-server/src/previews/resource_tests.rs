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
    // The front page is about the site. Its logo is no map.
    let front = osm("", site, "");
    assert_eq!(
        (front.title.as_deref(), front.image_url),
        (Some(site), None)
    );
}

fn facts(row: &NewLinkPreview) -> Vec<String> {
    let details = row.details.clone().unwrap_or_default();
    details.facts.into_iter().chain(details.format).collect()
}

fn document(url: &str, title: &str, about: &str, image: &str) -> NewLinkPreview {
    let page = format!(
        r#"<meta property="og:title" content="{title}"><meta property="og:type" content="article">
        <meta property="og:description" content="{about}">
        <meta property="og:image" content="{image}">"#
    );
    card(url, &page, None)
}

#[test]
#[expect(clippy::too_many_lines, reason = "one row for each kind of document")]
fn a_public_document_says_what_it_is() {
    let cover = "https://lh7-us.googleusercontent.com/docs/cover=w1200";
    let share = "?resourcekey=0-SECRET&usp=sharing&rlkey=SECRET&t=SECRET";
    let kept = "Sample doc";
    for (address, title, image, name, about, says) in [
        (
            "docs.google.com/document/d/1/edit",
            "Plan",
            cover,
            "Plan",
            kept,
            vec!["Document"],
        ),
        (
            "docs.google.com/a/site.test/spreadsheets/d/1/edit",
            "Budget",
            cover,
            "Budget",
            kept,
            vec!["Spreadsheet"],
        ),
        (
            "docs.google.com/presentation/d/1/edit",
            "Album",
            cover,
            "Album",
            kept,
            vec!["Presentation"],
        ),
        (
            "drive.google.com/drive/folders/1",
            "Photos – Google Disk",
            "",
            "Photos",
            kept,
            vec!["Folder"],
        ),
        // Without a cover it looks like any other linked file.
        (
            "drive.google.com/file/d/1/view",
            "talk.pdf",
            "",
            "talk.pdf",
            kept,
            vec!["PDF document", "PDF"],
        ),
        (
            "drive.google.com/file/d/1/view",
            "talk.pdf",
            cover,
            "talk.pdf",
            kept,
            vec!["PDF document"],
        ),
        (
            "drive.google.com/file/d/1/view",
            "PE Format v1.2",
            "",
            "PE Format v1.2",
            kept,
            vec!["File"],
        ),
        (
            "www.dropbox.com/scl/fi/1/data.csv",
            "data.csv",
            cover,
            "data.csv",
            "",
            vec!["Spreadsheet"],
        ),
        (
            "www.dropbox.com/scl/fo/1/h",
            "Faces",
            cover,
            "Faces",
            "",
            vec!["Folder"],
        ),
        (
            "www.figma.com/design/CIiz6Y4z6ZBFEwwB0RprCm/recipe-app",
            "recipe app",
            cover,
            "recipe app",
            "",
            vec!["Design"],
        ),
        (
            "www.figma.com/board/CIiz6Y4z6ZBFEwwB0RprCm/ideas",
            "ideas",
            cover,
            "ideas",
            "",
            vec!["Whiteboard"],
        ),
        (
            "liv.notion.site/Plan-1",
            "Plan",
            cover,
            "Plan",
            kept,
            vec![],
        ),
    ] {
        let row = document(&format!("https://{address}{share}"), title, kept, image);
        let about = Some(about).filter(|text| !text.is_empty());
        assert_eq!(shown(&row), (Some(name), about), "{address}");
        assert_eq!(facts(&row), says, "{address}");
        let text = format!("{:?} {:?} {:?}", row.title, row.description, row.details);
        assert!(!text.contains("SECRET"), "{address}");
        let picture = !image.is_empty() && !address.contains("/fo/");
        assert_eq!(row.image_url.is_some(), picture, "{address}");
    }
}

#[test]
fn a_document_that_is_private_or_gone_has_no_card() {
    for (address, title) in [
        (
            "www.dropbox.com/scl/fi/1/plan.pdf",
            "Dropbox - File Deleted - Simplify your life",
        ),
        ("www.dropbox.com/scl/fi/1/plan.pdf", "Log in to Dropbox"),
        ("www.dropbox.com/scl/fo/1/h", "Dropbox"),
        (
            "www.figma.com/design/AAAAAAAAAAAAAAAAAAAAAA/secret",
            "Figma",
        ),
        (
            "liv.notion.site/Private-1",
            "Notion | Where teams and agents work together",
        ),
        ("app.notion.com/p/Private-1", "Notion"),
        (
            "docs.google.com/document/d/1/edit",
            "Sign in - Google Accounts",
        ),
        ("drive.google.com/drive/folders/1", "Sign in – Google Drive"),
    ] {
        let row = document(
            &format!("https://{address}"),
            title,
            "Words",
            "https://a.test/logo.png",
        );
        assert_eq!(row.status, crate::db::PreviewStatus::Failed, "{address}");
        assert_eq!(
            (shown(&row), &row.details),
            ((None, None), &None),
            "{address}"
        );
    }
}

#[test]
fn a_design_with_a_vague_title_is_named_by_the_public_endpoint() {
    let answer = r#"{"title":"Road","provider_name":"Figma","thumbnail_url":"https://api-cdn.figma.com/road"}"#;
    let row = card(
        "https://www.figma.com/design/8uJxLwz0GgxPbsqGhGFCjo/Road?t=SECRET",
        r#"<meta property="og:title" content="Figma"><meta property="og:description" content="Created with Figma">
        <meta property="og:image" content="https://www.figma.com/file/8uJ/thumbnail">"#,
        Some(("https://www.figma.com/api/oembed", answer)),
    );
    assert_eq!(shown(&row), (Some("Road"), None));
    assert_eq!(
        row.image_url.as_deref(),
        Some("https://www.figma.com/file/8uJ/thumbnail")
    );
}

#[test]
fn readers_never_get_the_key_of_a_share() {
    let clean = |s: &str| crate::previews::without_key(s.into());
    assert_eq!(
        clean("https://www.dropbox.com/temp_thumb_from_token/c/1?rlkey=SECRET&size=1200x1200"),
        "https://www.dropbox.com/temp_thumb_from_token/c/1"
    );
    let other = "https://site.test/a?width=1200";
    assert_eq!(clean(other), other);
}

fn author(row: &NewLinkPreview) -> Option<&str> {
    row.details.as_ref()?.author.as_deref()
}

#[test]
fn gitlab_pages_are_named_after_the_issue_and_not_the_project() {
    let page = |title: &str, about: &str| {
        format!(
            r#"<meta content="GitLab" property="og:site_name">
            <meta content="{title} · GitLab" property="og:title">
            <meta content="{about}" property="og:description">
            <meta content="https://gitlab.com/uploads/-/system/project/avatar/1/logo.png" property="og:image">
            <meta property="twitter:label1" content="Author"><meta property="twitter:data1" content="Liv Berg">"#
        )
    };
    let host = "https://gitlab.com";
    let about = "Seen in &amp;lt;b&amp;gt; production.";
    let seen = Some("Seen in <b> production.");
    for (path, title, name, text, says, by) in [
        (
            "group/sub/app/-/work_items/1",
            "500 error (again) (#1) · Issues · Group / App",
            "500 error (again)",
            seen,
            vec!["Issue #1", "group/sub/app"],
            Some("Liv Berg"),
        ),
        (
            "group/app/-/merge_requests/22/diffs",
            "Fix it (!22) · Merge requests · Group / App",
            "Fix it",
            seen,
            vec!["Merge request !22", "group/app"],
            Some("Liv Berg"),
        ),
        (
            "-/snippets/7",
            "Jump ($7) · Snippets",
            "Jump",
            seen,
            vec!["Snippet"],
            Some("Liv Berg"),
        ),
        (
            "group/app/-/blob/main/README.md",
            "README.md · main · Group / App",
            "README.md",
            None,
            vec!["group/app"],
            None,
        ),
    ] {
        let row = card(&format!("{host}/{path}"), &page(title, about), None);
        assert_eq!(shown(&row), (Some(name), text), "{path}");
        assert_eq!(facts(&row), says, "{path}");
        assert_eq!((author(&row), &row.image_url), (by, &None), "{path}");
    }
    // A project keeps its own logo and words.
    let row = card(
        &format!("{host}/group/app"),
        &page("Group / App", about),
        None,
    );
    assert_eq!(shown(&row), (Some("Group / App"), seen));
    assert!(row.image_url.is_some());
    // Nothing on the page says what this is, and it isn't GitLab's picture.
    let bare = r#"<meta content="GitLab" property="og:site_name"><meta content="Jump" property="og:title">
        <meta content="GitLab.com" property="og:description">
        <meta content="https://gitlab.com/assets/twitter_card-a.jpg" property="og:image">"#;
    let row = card("https://gitlab.com/-/snippets/7", bare, None);
    assert_eq!((shown(&row), &row.image_url), ((Some("Jump"), None), &None));
}

#[test]
fn codeberg_issues_are_plain_words_from_the_right_person() {
    let page = |title: &str, about: &str| {
        format!(
            r#"<meta name="author" content="forge"><meta name="description" content="forge - We forge.">
            <meta property="og:title" content="{title}">{about}
            <meta property="og:image" content="https://codeberg.org/forge/app/summary-card">
            <meta property="og:site_name" content="Codeberg.org">"#
        )
    };
    let text = r##"<meta property="og:description" content="# Goal
        * See [the report](https://site.test/a) or `run` it, &lt;i&gt;really&lt;/i&gt; &amp;lt;b&amp;gt; **now** [WIP] [x](y)
        | a | `b` |
        |---|---|
        ![chart](https://site.test/chart.png)
        ```rust
        See [this](https://site.te">"##;
    for (path, title, about, name, words, says) in [
        (
            "forge/app/issues/59",
            "[FEAT] it",
            text,
            "[FEAT] it",
            Some("Goal See the report or run it, really <b> now [WIP] x See this"),
            vec!["Issue #59", "forge/app"],
        ),
        (
            "forge/app/pulls/7/files",
            "Bump",
            "",
            "Bump",
            None,
            vec!["Pull request #7", "forge/app"],
        ),
        ("forge/app", "app", text, "forge/app", None, vec![]),
    ] {
        let row = card(
            &format!("https://codeberg.org/{path}"),
            &page(title, about),
            None,
        );
        assert_eq!(row.title.as_deref(), Some(name), "{path}");
        if path != "forge/app" {
            assert_eq!(row.description.as_deref(), words, "{path}");
        }
        assert_eq!(facts(&row), says, "{path}");
        assert_eq!(author(&row), None, "{path}");
        assert_eq!(row.image_url, None, "{path}");
    }
}

#[test]
fn snippets_show_their_first_lines_as_plain_text() {
    let head = r#"<meta property="og:title" content="Hello world!"><meta property="og:site_name" content="Gist">
        <meta property="og:description" content="Hello world! GitHub Gist: instantly share code.">
        <meta property="og:image" content="https://github.githubassets.com/assets/gist-og-image.png">"#;
    let line = |code: &str| format!(r#"<td class="blob-code js-file-line">{code}</td>"#);
    let long = "x".repeat(400);
    let file = [
        "",
        "<span class=pl-k>class</span> <span>Hi</span>",
        "\t@a = &quot;&lt;script&gt;&quot;\u{202e}",
        &long,
    ]
    .map(line)
    .concat();
    let first = r#"<div data-tagsearch-path="hi.rb">"#;
    let second = format!(r#"<div data-tagsearch-path="b.rb">{}"#, line("second file"));
    let url = "https://gist.github.com/octocat/6cad";
    let row = card(url, &format!("{head}{first}{file}{second}"), None);
    let code = format!("class Hi\n    @a = \"<script>\"\n{}", "x".repeat(120));
    assert_eq!(shown(&row), (Some("Hello world!"), Some(code.as_str())));
    assert_eq!(facts(&row), ["hi.rb", "2 files"]);
    assert_eq!(
        (author(&row), kind(&row)),
        (Some("octocat"), Some("snippet"))
    );
    assert_eq!(row.image_url, None);
    let notes = r#"<div data-tagsearch-path="n.md"><article class="markdown-body x"><h1>Notes</h1><p>One</p></article>"#;
    let row = card(url, &format!("{head}{notes}"), None);
    assert_eq!(row.description.as_deref(), Some("Notes One"));
    // An oversized file is cut, not stored.
    let many = format!("{head}{first}{}", line("a").repeat(5000));
    let row = card(url, &many, None);
    assert_eq!(row.description.unwrap().lines().count(), 8);

    let paste = r#"<meta property="og:title" content="solution.py - Pastebin.com"><meta property="og:site_name" content="Pastebin">
        <meta property="og:description" content="Pastebin.com is the number one paste tool since 2002.">
        <meta property="og:image" content="https://pastebin.com/i/facebook.png">
        <a href="/archive/python" class="btn -small h_800">Python</a> 2.47 KB
        <ol class="python"><li class="li1"><div class="de1"><span class="co1">#!/usr/bin/python</span></div></li>
        <li class="li1"><div class="de1">&nbsp;</div></li><li><div class="de1">import os</div></li></ol>"#;
    let row = card("https://pastebin.com/DCbJ0qzi", paste, None);
    assert_eq!(
        shown(&row),
        (Some("solution.py"), Some("#!/usr/bin/python\n\nimport os"))
    );
    assert_eq!(facts(&row), ["Python"]);
    assert_eq!(row.image_url, None);
}

fn url(address: &str) -> reqwest::Url {
    reqwest::Url::parse(address).unwrap()
}

#[test]
fn arxiv_files_are_described_by_their_page() {
    use super::super::papers;
    let about = |path: &str| papers::about(&url(&format!("https://arxiv.org/{path}?download=1")));
    for (path, id) in [
        ("pdf/1706.03762", "1706.03762"),
        ("pdf/1706.03762v7.pdf", "1706.03762v7"),
        ("pdf/hep-th/9711200", "hep-th/9711200"),
        ("html/2312.00752", "2312.00752"),
    ] {
        let expected = format!("https://arxiv.org/abs/{id}");
        assert_eq!(about(path), Some(expected), "{path}");
    }
    for path in ["abs/1706.03762", "pdf/", "pdf/a%20b", "list/cs/new"] {
        assert_eq!(about(path), None, "{path}");
    }
    let page = r#"<meta property="og:title" content="Attention"><meta property="og:image" content="https://arxiv.org/static/browse/logo.png">
        <meta name="twitter:image" content="https://static.arxiv.org/icons/square.png"><meta name="citation_author" content="Vaswani, Ashish"><meta name="citation_date" content="2017/06/12">"#;
    let link = url("https://arxiv.org/abs/1706.03762");
    let mut card = super::parse::parse_html(page, &link);
    papers::apply(&mut card, &link, &url("https://arxiv.org/pdf/1706.03762"));
    assert_eq!((&card.image, card.alternates.len()), (&None, 0));
    assert_eq!(card.details.kind.as_deref(), Some("paper"));
    assert_eq!(card.details.facts, ["PDF document"]);
    assert_eq!(card.details.author.as_deref(), Some("Ashish Vaswani"));
}

#[test]
fn citation_data_is_read_as_plain_text() {
    use super::super::papers::{cited, combined};
    let paper = cited(
        r#"{"title":["CO<sub>2</sub> in <i>E. coli</i> &amp; more"],"abstract":"<jats:title>Abstract</jats:title><jats:p>It <script>x</script> grows.</jats:p>",
        "author":[{"given":"Liv","family":"Berg"},{"family":"The team"},{"literal":"Sam"}],
        "container-title":"Cell","publisher":"Elsevier","issued":{"date-parts":[[2020,4]]}}"#,
    )
    .unwrap();
    assert_eq!(paper.title.as_deref(), Some("CO2 in E. coli & more"));
    assert_eq!(paper.description.as_deref(), Some("It x grows."));
    assert_eq!(
        paper.details.author.as_deref(),
        Some("Liv Berg and 2 others")
    );
    assert_eq!(paper.details.facts, ["Cell", "2020"]);
    assert_eq!(paper.details.published, None);
    let dated = cited(
        r#"{"title":"A","issued":{"date-parts":[[2020]]},"published":{"date-parts":[[2020,4,9]]}}"#,
    )
    .unwrap();
    assert_eq!(dated.details.published.as_deref(), Some("2020-04-09"));
    for body in [
        "",
        "[]",
        r#"{"title":""}"#,
        r#"{"title":[]}"#,
        r#"{"author":[]}"#,
    ] {
        assert!(cited(body).is_none(), "{body}");
    }
    let page = |title: &str| super::Card {
        title: Some(title.into()),
        image: Some("https://a.test/fig.png".into()),
        ..super::Card::default()
    };
    assert!(
        combined(dated.clone(), Some(page("Cookies")))
            .image
            .is_none()
    );
    let long = cited(r#"{"title":"Low tide at night"}"#).unwrap();
    assert!(
        combined(long, Some(page("Low tide at night | Sea")))
            .image
            .is_some()
    );
}

#[test]
fn a_public_calendar_event_has_a_time_and_a_place() {
    let page = |start: &str, place: &str| {
        format!(
            r#"<title>Low tide walk</title><h3><span itemprop="name">Low tide walk</span></h3>
            <meta itemprop="description" content="Join https://meet.test/a?pwd=SECRET or come."/>
            <time itemprop="startDate" datetime="{start}"></time><time itemprop="endDate" datetime="20270206T200000Z"></time>
            {place}<span itemprop="passCode"> 173399810#</span>"#
        )
    };
    let link = "https://calendar.google.com/calendar/event?eid=abc&ctz=Europe/Oslo";
    let place = r#"<span itemprop="location" itemscope itemtype="http://schema.org/Place"><span itemprop="name">Bryggen, Bergen</span></span> (<a href="x">kart</a>)</td>"#;
    for (start, place, starts, says) in [
        (
            "20270206T190000Z",
            place,
            "2027-02-06T19:00:00Z",
            vec!["Bryggen, Bergen"],
        ),
        ("20270206", "", "2027-02-06", vec![]),
    ] {
        let row = card(link, &page(start, place), None);
        assert_eq!(
            shown(&row),
            (
                Some("Low tide walk"),
                Some("Join https://meet.test/a or come.")
            )
        );
        assert_eq!(
            (kind(&row), facts(&row)),
            (
                Some("event"),
                says.iter().map(|s| (*s).to_owned()).collect()
            )
        );
        assert_eq!(row.details.unwrap().starts.as_deref(), Some(starts));
    }
    let row = card(link, &page("tomorrow", place), None);
    assert_eq!(kind(&row), None);
}

#[test]
fn an_offered_event_is_read_from_its_address() {
    use super::super::events::offered;
    let base = "https://calendar.google.com/calendar/render?action=TEMPLATE&text=Low+tide+walk";
    for (more, starts, says) in [
        (
            "&dates=20270206T190000Z/20270206T200000Z&location=Bryggen,+Bergen&details=Code+1234",
            Some("2027-02-06T19:00:00Z"),
            vec!["Bryggen, Bergen"],
        ),
        (
            "&dates=20270206T190000/20270206T200000&ctz=America/New_York",
            Some("2027-02-06T19:00:00"),
            vec!["New York time"],
        ),
        (
            "&dates=20270206/20270207&ctz=Europe/Oslo",
            Some("2027-02-06"),
            vec![],
        ),
        ("&dates=soon", None, vec![]),
    ] {
        let event = offered(&url(&format!("{base}{more}"))).unwrap();
        assert_eq!(event.title.as_deref(), Some("Low tide walk"), "{more}");
        assert_eq!(event.description, None, "{more}");
        assert_eq!(event.details.starts.as_deref(), starts, "{more}");
        assert_eq!(event.details.facts, says, "{more}");
    }
    for other in [
        "https://calendar.google.com/calendar/render?action=TEMPLATE",
        "https://calendar.google.com/calendar/event?eid=abc",
        "https://calendar.google.evil.test/calendar/render?action=TEMPLATE&text=Hi",
    ] {
        assert!(offered(&url(other)).is_none(), "{other}");
    }
}

#[test]
fn links_that_answer_or_reveal_a_calendar_are_private() {
    let private = |address: &str| super::super::events::private(&url(address));
    for address in [
        "https://calendar.google.com/calendar/event?action=RESPOND&eid=abc&rst=1&tok=def",
        "https://calendar.google.com/calendar/event?action=VIEW&eid=abc&tok=def",
        "https://www.google.com/calendar/event?eid=abc&action=respond",
        "https://calendar.google.com/calendar/ical/liv%40site.test/private-abc/basic.ics",
        "https://calendar.google.com/calendar/ical/liv%40site.test/private-abc/basic",
        "https://outlook.office365.com/owa/calendar/abc@site.test/def/calendar.html",
        "https://outlook.live.com/owa/calendar/abc/def/cid-1/calendar.ics",
        "https://p52-caldav.icloud.com/published/2/abc",
        "https://site.test/feed/Team.ICS?key=abc",
    ] {
        assert!(private(address), "{address}");
    }
    for address in [
        "https://calendar.google.com/calendar/event?eid=abc&ctz=Europe/Oslo",
        "https://calendar.google.com/calendar/embed?src=holidays",
        "https://site.test/event?action=RESPOND&tok=1",
        "https://site.test/basics",
    ] {
        assert!(!private(address), "{address}");
    }
}

/// Music and video, and the sites of this file, each keep to their own links.
/// The names and marks are those the real pages use.
#[test]
fn no_link_is_claimed_by_the_steps_for_another_kind() {
    let music = r#"<meta property="og:title" content="Harbour Lights">
        <meta property="og:description" content="Ten songs">
        <meta property="og:image" content="https://cdn.test/cover.jpg">
        <script type="application/ld+json">{"@type":"MusicAlbum","name":"Harbour Lights",
            "byArtist":{"name":"North Pier"},"numTracks":10}</script>"#;
    for (url, expected) in [
        ("https://northpier.bandcamp.com/album/harbour", "album"),
        ("https://music.apple.com/no/album/harbour/1", "album"),
        ("https://podcasts.apple.com/no/podcast/harbour/id1", "show"),
        ("https://music.youtube.com/watch?v=dQw4w9WgXcQ", "song"),
        ("https://www.youtube.com/watch?v=dQw4w9WgXcQ", "video"),
        ("https://kick.com/northpier", "channel"),
    ] {
        let row = card(url, music, None);
        assert_eq!(kind(&row), Some(expected), "{url}");
        assert_eq!(row.title.as_deref(), Some("Harbour Lights"), "{url}");
        assert!(row.image_url.is_some(), "{url}");
    }
    let page = |site: &str| {
        format!(
            r#"<meta property="og:site_name" content="{site}">
            <meta property="og:title" content="Tides (#7) · Issues · Liv / Tides">
            <meta property="og:type" content="object">
            <meta property="og:video:duration" content="60">"#
        )
    };
    for (url, site, expected) in [
        (
            "https://maps.apple.com/place?name=Bryggen",
            "Apple Maps",
            None,
        ),
        (
            "https://www.openstreetmap.org/node/7",
            "OpenStreetMap",
            None,
        ),
        (
            "https://docs.google.com/document/d/7/edit",
            "Google Docs",
            Some("document"),
        ),
        (
            "https://gitlab.test/liv/tides/-/issues/7",
            "GitLab",
            Some("issue"),
        ),
        (
            "https://arxiv.org/abs/1706.03762",
            "arXiv.org",
            Some("paper"),
        ),
    ] {
        let mut read = crate::previews::parse::parse_html(&page(site), &url.parse().unwrap());
        let address = url.parse().unwrap();
        super::provider_labels(&mut read, &address, &page(site));
        crate::previews::papers::apply(&mut read, &address, &address);
        let found = read
            .details
            .kind
            .as_deref()
            .filter(|kind| *kind != "object");
        assert_eq!(found, expected, "{url}");
    }
}
