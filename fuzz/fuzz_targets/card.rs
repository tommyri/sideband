#![no_main]

//! Cards in bot and webhook posts, as JSON written by anyone with an address.
//!
//! Whatever is accepted keeps every limit in docs/plan/notes/card-format.md,
//! has only https addresses, and is accepted again unchanged.

use libfuzzer_sys::fuzz_target;
use ss_proto::v1::CardPart;
use ss_server::fuzzing::card;

#[derive(Default)]
struct Seen {
    characters: usize,
    parts: usize,
    buttons: usize,
    pictures: usize,
}

fn walk(parts: &[CardPart], depth: usize, seen: &mut Seen) {
    assert!(parts.is_empty() || depth < 3, "card, row, column");
    for part in parts {
        seen.parts += 1;
        let kinds = [
            part.text.is_some(),
            part.picture.is_some(),
            part.button.is_some(),
            !part.row.is_empty(),
            !part.column.is_empty(),
        ];
        assert_eq!(kinds.iter().filter(|set| **set).count(), 1, "{part:?}");
        assert!(part.row.is_empty() || (depth == 0 && part.row.len() <= 4));
        assert!(part.column.is_empty() || depth == 1);
        for text in [&part.text, &part.button, &part.alt, &part.fallback] {
            if let Some(text) = text {
                assert!(!text.trim().is_empty());
                seen.characters += text.chars().count();
            }
        }
        if let Some(label) = &part.button {
            seen.buttons += 1;
            assert!(label.chars().count() <= 40 && !label.contains(char::is_control));
        }
        assert_eq!(part.button.is_some(), part.link.is_some());
        assert_eq!(part.picture.is_some(), part.alt.is_some());
        seen.pictures += usize::from(part.picture.is_some());
        for address in [&part.link, &part.picture].into_iter().flatten() {
            assert!(address.starts_with("https://") && address.is_ascii());
            assert!(address.len() <= 2048);
            let site = address[8..].split(['/', '?', '#']).next().unwrap();
            assert!(
                !site.is_empty() && !site.contains(['@', '\\', ' ']),
                "{address}"
            );
        }
        match part.r#as.as_deref() {
            None => {}
            Some("poster") => assert!(part.picture.is_some() && depth > 0),
            Some("title" | "note" | "strong") => assert!(part.text.is_some()),
            Some(other) => panic!("unknown style {other}"),
        }
        walk(&part.row, depth + 1, seen);
        walk(&part.column, depth + 1, seen);
    }
}

fuzz_target!(|data: &[u8]| {
    let Ok(json) = std::str::from_utf8(data) else {
        return;
    };
    match card("x", json) {
        None => {}
        Some(Err(problems)) => assert!((1..=10).contains(&problems)),
        Some(Ok(parts)) => {
            let mut seen = Seen::default();
            walk(&parts, 0, &mut seen);
            assert!(seen.characters <= 2000 && seen.parts <= 50);
            assert!(seen.buttons <= 5 && seen.pictures <= 4);
            let stored = serde_json::to_string(&parts).unwrap();
            assert_eq!(
                card("x", &stored),
                Some(Ok(parts)),
                "changed when checked again"
            );
        }
    }
});
