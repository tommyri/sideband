//! The rules of `docs/plan/notes/card-format.md`, one by one.

use serde_json::{Value, json};

use super::{Checked, Problem, check, check_parts, picture};

const FORMAT: &str = include_str!("../../../../docs/plan/notes/card-format.md");

fn kept(card: &Value) -> Checked {
    let checked = check("x", card).unwrap_or_else(|problems| panic!("{card}: {problems:?}"));
    let again = check_parts("x", &checked.parts).unwrap();
    assert_eq!(again.parts, checked.parts, "changed when checked again");
    assert_eq!(again.changes, [], "changed when checked again");
    checked
}

fn becomes(card: &Value, expected: &Value) {
    let parts = serde_json::to_value(kept(card).parts).unwrap();
    assert_eq!(&parts, expected);
}

fn stays(card: &Value) {
    becomes(card, card);
}

fn refused(card: &Value) -> Vec<Problem> {
    match check("x", card) {
        Err(problems) => problems,
        Ok(checked) => panic!("accepted {card} as {checked:?}"),
    }
}

fn wrong(card: &Value, at: &str, part: &str) {
    let problems = refused(card);
    assert!(
        problems
            .iter()
            .any(|problem| problem.at == at && problem.problem.contains(part)),
        "{card}: {problems:?}"
    );
}

fn changes(card: &Value) -> Vec<(String, &'static str)> {
    kept(card)
        .changes
        .into_iter()
        .map(|change| (change.at, change.change))
        .collect()
}

fn text() -> Value {
    json!({"text": "a"})
}

fn button() -> Value {
    json!({"button": "Go", "link": "https://a.example/"})
}

fn a_picture() -> Value {
    json!({"picture": "https://a.example/p.png", "alt": "p"})
}

fn poster() -> Value {
    json!({"picture": "https://a.example/p.png", "alt": "p", "as": "poster"})
}

#[test]
fn every_example_in_the_format_is_accepted() {
    let posts: Vec<Value> = FORMAT
        .split("```json\n")
        .skip(1)
        .filter_map(|rest| serde_json::from_str(rest.split("```").next()?).ok())
        .filter(|post: &Value| post.get("card").is_some())
        .collect();
    assert_eq!(posts.len(), 5);
    for post in &posts {
        let checked = check(post["content"].as_str().unwrap(), &post["card"]).unwrap();
        assert_eq!(
            checked.parts.len(),
            post["card"].as_array().unwrap().len(),
            "{post}"
        );
    }
    // The part Sideband doesn't know becomes its fallback.
    let poll = kept(&posts[4]["card"]);
    assert_eq!(
        poll.parts[1].text.as_deref(),
        posts[4]["card"][1]["fallback"].as_str()
    );
    assert_eq!(poll.changes.len(), 1);
}

#[test]
fn empty_parts_are_left_out() {
    becomes(
        &json!([text(), {"text": ""}, {"picture": null, "alt": ""}, {"row": [{"text": "  "}]}]),
        &json!([text()]),
    );
    becomes(
        &json!([{"picture": "", "alt": ""}, {"row": [{"text": null}, {"column": [text()]}]}]),
        &json!([{"row": [{"column": [text()]}]}]),
    );
    for card in [
        json!([]),
        json!(null),
        json!([{"text": " "}, {"button": "Open", "link": ""}, {"button": null, "link": "https://a.example"}]),
        json!([{"row": []}, {"row": null}, {"row": [{"column": []}]}]),
    ] {
        becomes(&card, &json!([]));
    }
    assert_eq!(
        changes(&json!([text(), {"text": ""}, {"row": [text(), {"text": null}]}])),
        [
            ("card[1]".to_owned(), "left out, empty"),
            ("card[2].row[1]".to_owned(), "left out, empty")
        ]
    );
    // An empty style or fallback says nothing.
    becomes(
        &json!([{"text": "a", "as": null, "fallback": ""}]),
        &json!([text()]),
    );
    // Left-out parts don't count towards a limit.
    let mut many = vec![json!({"text": ""}); 60];
    many.push(json!({"row": [{"text": ""}, text(), text(), text(), text()]}));
    assert_eq!(kept(&json!(many)).parts.len(), 1);
}

#[test]
fn text_is_kept_as_written() {
    stays(&json!([{"text": " <b>**hi**</b> <@01> \n:cat: 🎬 "}]));
    stays(&json!([{"text": "9", "as": "title", "fallback": "Nine"}]));
}

#[test]
fn limits_are_inclusive() {
    stays(&json!([{"text": "å".repeat(2000)}]));
    stays(&json!(vec![text(); 50]));
    let mut parts = vec![a_picture(); 4];
    parts.extend(vec![button(); 5]);
    stays(&json!(parts));
    stays(&json!([{"row": [text(), text(), text(), text()]}]));
    stays(&json!([{"button": "å".repeat(40), "link": "https://a.example/"}]));

    wrong(&json!(vec![text(); 51]), "card", "51 parts");
    wrong(&json!(vec![button(); 6]), "card", "6 buttons");
    wrong(&json!(vec![a_picture(); 5]), "card", "5 pictures");
    wrong(&json!([{"row": vec![text(); 5]}]), "card[0].row", "5 parts");
    // Rows and columns count as parts too.
    let row = json!({"row": [{"column": [text(), text(), text()]}]});
    stays(&json!(vec![row.clone(); 10]));
    wrong(&json!(vec![row; 11]), "card", "55 parts");
}

#[test]
fn long_text_is_shortened_from_the_longest_paragraph() {
    becomes(
        &json!([{"text": "x".repeat(2001)}]),
        &json!([{"text": format!("{}…", "x".repeat(1999))}]),
    );
    let card = json!([{"text": "T", "as": "title"}, {"text": "x".repeat(5000)}, {"text": "short"}]);
    becomes(
        &card,
        &json!([
            {"text": "T", "as": "title"},
            {"text": format!("{}…", "x".repeat(1993))},
            {"text": "short"}
        ]),
    );
    assert_eq!(changes(&card), [("card[1]".to_owned(), "shortened")]);

    let two = kept(&json!([{"text": "x".repeat(9000)}, {"row": [{"text": "y".repeat(9000)}]}]));
    let length = |text: &Option<String>| text.as_ref().unwrap().chars().count();
    assert_eq!(
        length(&two.parts[0].text) + length(&two.parts[1].row[0].text),
        2000
    );
    assert_eq!(two.changes.len(), 2);

    // Labels, alt text and fallbacks use up room as well.
    let room = json!([
        {"picture": "https://a.example/p.png", "alt": "p".repeat(500)},
        {"text": "x".repeat(1600), "fallback": "f".repeat(100)}
    ]);
    assert_eq!(length(&kept(&room).parts[1].text), 1400);

    // Nothing but paragraphs is cut.
    for as_ in ["title", "note", "strong"] {
        wrong(
            &json!([{"text": "x".repeat(2001), "as": as_}, text()]),
            "card",
            "2002 characters",
        );
    }
}

#[test]
fn unknown_names_need_a_fallback() {
    becomes(
        &json!([{"button": "Go", "link": "https://a.example", "colour": "red", "fallback": "Go to a.example"}]),
        &json!([{"text": "Go to a.example"}]),
    );
    becomes(
        &json!([{"text": "9", "as": "huge", "fallback": "Nine"}]),
        &json!([{"text": "Nine"}]),
    );
    becomes(
        &json!([{"picture": "https://a.example/p.png", "alt": "p", "as": "round", "fallback": "A picture"}]),
        &json!([{"text": "A picture"}]),
    );
    assert_eq!(
        changes(&json!([{"poll": ["a", "b"], "fallback": "a or b?"}])),
        [("card[0]".to_owned(), "replaced by its fallback")]
    );
    wrong(
        &json!([{"titel": "x"}]),
        "card[0]",
        r#"unknown part "titel". Use text"#,
    );
    wrong(&json!([{"title": "x"}]), "card[0]", r#""as": "title""#);
    wrong(
        &json!([{"text": "x", "color": "red"}]),
        "card[0]",
        r#"unknown field "color""#,
    );
    wrong(
        &json!([{"button": "x", "url": "https://a.example"}]),
        "card[0]",
        r#"Use "link""#,
    );
    wrong(
        &json!([{"poll": [], "fallback": 5}]),
        "card[0].fallback",
        "must be text",
    );
    let long = refused(&json!([{"x".repeat(5000): 1}]));
    assert!(long[0].problem.len() < 200, "{long:?}");
}

#[test]
fn a_part_is_one_thing_in_the_right_place() {
    wrong(
        &json!([{"text": "a", "button": "Go", "link": "https://a.example"}]),
        "card[0]",
        "both",
    );
    wrong(&json!(["hello"]), "card[0]", "must be a part");
    wrong(&json!([{}]), "card[0]", "is empty");
    wrong(&json!([{"text": 5}]), "card[0].text", "must be text");
    wrong(&json!([{"row": text()}]), "card[0].row", "must be a list");
    wrong(&text(), "card", "must be a list");
    wrong(&json!([{"text": "a", "as": "big"}]), "card[0].as", "title");
    wrong(
        &json!([{"text": "a", "as": "poster"}]),
        "card[0].as",
        "title",
    );
    wrong(&json!([{"text": "a", "as": 5}]), "card[0].as", "title");

    wrong(&json!([{"column": [text()]}]), "card[0]", "inside a row");
    wrong(
        &json!([{"row": [{"row": [text()]}]}]),
        "card[0].row[0]",
        "inside",
    );
    for inner in ["row", "column"] {
        wrong(
            &json!([{"row": [{"column": [{inner: [text()]}]}]}]),
            "card[0].row[0].column[0]",
            "inside",
        );
    }

    stays(&json!([{"row": [poster(), text()]}]));
    stays(&json!([{"row": [{"column": [poster()]}, text()]}]));
    wrong(&json!([poster()]), "card[0].as", "inside a row");
    wrong(
        &json!([{"row": [{"picture": "https://a.example/p.png", "alt": "p", "as": "title"}]}]),
        "card[0].row[0].as",
        "poster",
    );
}

#[test]
fn labels_are_treated_like_names() {
    let labelled = |label: &str| json!([{"button": label, "link": "https://a.example/"}]);
    becomes(&labelled("  cafe\u{301} "), &labelled("café"));
    wrong(
        &labelled(&"x".repeat(41)),
        "card[0].button",
        "41 characters",
    );
    for bad in [
        "bank.example\u{202e}",
        "two\nlines",
        "zero\u{200b}width",
        "tab\there",
    ] {
        wrong(&labelled(bad), "card[0].button", "hidden");
    }
    wrong(&json!([{"button": "Go"}]), "card[0].link", "is required");
    wrong(
        &json!([{"button": "Go", "link": 5}]),
        "card[0].link",
        "must be text",
    );
}

#[test]
fn a_picture_says_what_it_shows() {
    for alt in [json!(""), json!(null), json!("  "), json!(5)] {
        wrong(
            &json!([{"picture": "https://a.example/p.png", "alt": alt}]),
            "card[0].alt",
            "required",
        );
    }
    wrong(
        &json!([{"picture": "https://a.example/p.png"}]),
        "card[0].alt",
        "required",
    );
}

#[test]
fn links_are_https_and_say_where_they_go() {
    let linked = |link: &str| json!([{"button": "Go", "link": link}]);
    for (written, stored) in [
        ("https://a.example", "https://a.example/"),
        ("HTTPS://A.Example:443/x", "https://a.example/x"),
        ("https://192.168.1.5:8920/x", "https://192.168.1.5:8920/x"),
        ("https://nas/x?q=ø#top", "https://nas/x?q=%C3%B8#top"),
        // A look-alike site shows as what it is.
        (
            "https://b\u{430}nk.example/",
            "https://xn--bnk-6cd.example/",
        ),
        ("https://a.example/@mina", "https://a.example/@mina"),
    ] {
        becomes(&linked(written), &linked(stored));
    }
    for (bad, problem) in [
        ("http://a.example", "https"),
        ("javascript:alert(1)", "https"),
        ("//a.example", "https"),
        ("a.example", "https"),
        ("ø", "https"),
        (" https://a.example", "https"),
        ("https://good.example@evil.example", "username"),
        ("https://:x@evil.example", "username"),
        ("https://@evil.example", "username"),
        (r"https://good.example\@evil.example", "valid"),
        ("https://", "valid"),
        ("https:///a.example", "valid"),
        ("https://a.example/a b", "valid"),
        ("https://a.exa\nmple/", "valid"),
        ("https://a.example:99999/", "valid"),
        ("https://[::1/", "valid"),
    ] {
        wrong(&linked(bad), "card[0].link", problem);
    }
    let long = |count: usize| format!("https://a.example/{}", "x".repeat(count));
    stays(&linked(&long(2048 - 18)));
    wrong(&linked(&long(2048 - 17)), "card[0].link", "2048");
    // Encoding makes this one too long to store.
    let encoded = format!("https://a.example/{}", "ø".repeat(1000));
    wrong(&linked(&encoded), "card[0].link", "encoded");
}

#[test]
fn pictures_are_on_the_public_internet() {
    let pictured = |address: &str| json!([{"picture": address, "alt": "p"}]);
    for address in [
        "https://127.0.0.1/p.png",
        "https://192.168.1.5/p.png",
        "https://169.254.169.254/latest",
        "https://3232235777/p.png",
        "https://0x7f.1/p.png",
        "https://[::1]/p.png",
        "https://[::ffff:10.0.0.1]/p.png",
        "https://localhost/p.png",
        "https://localhost./p.png",
        "https://x.localhost/p.png",
        "https://nas/p.png",
        "https://nas.local/p.png",
        "https://NAS.LOCAL./p.png",
        "https://nas.lan/p.png",
        "https://metadata.google.internal/p.png",
        "https://nas.home.arpa/p.png",
    ] {
        wrong(&pictured(address), "card[0].picture", "private");
    }
    wrong(
        &pictured("https://a.example:8443/p.png"),
        "card[0].picture",
        "443",
    );
    wrong(
        &pictured("http://a.example/p.png"),
        "card[0].picture",
        "https",
    );
    wrong(
        &pictured("data:image/png;base64,AAAA"),
        "card[0].picture",
        "https",
    );
    stays(&pictured("https://1.1.1.1/p.png"));
    stays(&pictured("https://mylocal.example/p.png"));
}

#[test]
fn content_is_required_next_to_a_card() {
    let at = |content: &str| check(content, &json!([text()])).unwrap_err()[0].clone();
    assert_eq!(at(" ").to_string(), "content: is required next to a card");
    assert_eq!(at(&"x".repeat(2001)).at, "content");
    assert!(check(&"å".repeat(2000), &json!([text()])).is_ok());
}

#[test]
fn an_answer_lists_ten_problems_at_most() {
    let problems = refused(&json!(vec![json!({"button": "Go"}); 20]));
    assert_eq!(problems.len(), 10);
    assert_eq!(problems[9].at, "card[9].link");
    assert!(kept(&json!(vec![json!({"text": ""}); 200])).changes.len() <= 50);
}

#[test]
fn pictures_are_found_by_their_place() {
    let numbered = |n: u8| json!({"picture": format!("https://a.example/{n}"), "alt": "p"});
    let card = json!([
        numbered(0),
        text(),
        {"row": [{"column": [text(), numbered(1)]}, numbered(2)]},
        numbered(3)
    ]);
    let parts = kept(&card).parts;
    for index in 0..4 {
        assert_eq!(
            picture(&parts, index),
            Some(format!("https://a.example/{index}").as_str())
        );
    }
    assert_eq!(picture(&parts, 4), None);
}

/// A part from a newer server or bot has no name this version knows.
#[test]
fn a_card_that_arrives_as_protobuf_follows_the_same_rules() {
    use ss_proto::v1::CardPart;
    let newer = CardPart {
        fallback: Some("a or b?".into()),
        ..CardPart::default()
    };
    let checked = check_parts("x", std::slice::from_ref(&newer)).unwrap();
    assert_eq!(checked.parts[0].text.as_deref(), Some("a or b?"));
    assert!(check_parts("x", &[CardPart::default()]).is_err());
    let linked = CardPart {
        button: Some("Go".into()),
        link: Some("http://a.example".into()),
        ..CardPart::default()
    };
    assert_eq!(
        check_parts("x", &[linked]).unwrap_err()[0].at,
        "card[0].link"
    );
}
