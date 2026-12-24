//! Cards from bots and webhooks, in the shape the webview draws.
//! `docs/plan/notes/card-format.md` is the format.
use serde::Serialize;
use ss_client_core::v1::CardPart;
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub enum BridgeCardPart {
    Text {
        text: String,
        style: CardText,
    },
    Picture {
        /// Its place in the message's card, which is how it is requested.
        index: u32,
        /// Tells an edited picture from the one before. Never fetched here.
        source: String,
        alt: String,
        shape: CardPicture,
    },
    Button {
        label: String,
        link: String,
    },
    Row {
        parts: Vec<Self>,
    },
    Column {
        parts: Vec<Self>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub enum CardText {
    Title,
    Note,
    Strong,
    Body,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub enum CardPicture {
    Wide,
    Square,
    Poster,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Card,
    Row,
    Column,
}

/// The parts to draw. Empty without a card, and for a card with a part this
/// version doesn't know and no fallback: the message's `content` shows then.
pub fn view(card: &[CardPart]) -> Vec<BridgeCardPart> {
    parts(card, Place::Card, &mut 0).unwrap_or_default()
}

fn parts(card: &[CardPart], place: Place, pictures: &mut u32) -> Option<Vec<BridgeCardPart>> {
    card.iter()
        .map(|part| {
            let before = *pictures;
            let known = known(part, place, pictures);
            // The server counts every picture, also those replaced here.
            *pictures = before + count(part);
            known.or_else(|| {
                Some(BridgeCardPart::Text {
                    text: part.fallback.clone().filter(|text| !text.is_empty())?,
                    style: CardText::Body,
                })
            })
        })
        .collect()
}

fn count(part: &CardPart) -> u32 {
    let inside = part.row.iter().chain(&part.column);
    u32::from(part.picture.is_some()) + inside.map(count).sum::<u32>()
}

fn known(part: &CardPart, place: Place, pictures: &mut u32) -> Option<BridgeCardPart> {
    let style = part.r#as.as_deref();
    match (&part.text, &part.picture, &part.button) {
        (Some(text), None, None) => Some(BridgeCardPart::Text {
            text: text.clone(),
            style: match style {
                None => CardText::Body,
                Some("title") => CardText::Title,
                Some("note") => CardText::Note,
                Some("strong") => CardText::Strong,
                Some(_) => return None,
            },
        }),
        (None, Some(source), None) => Some(BridgeCardPart::Picture {
            index: *pictures,
            source: source.clone(),
            alt: part.alt.clone()?,
            shape: match (style, place) {
                (None, Place::Card) => CardPicture::Wide,
                (None, _) => CardPicture::Square,
                (Some("poster"), Place::Row | Place::Column) => CardPicture::Poster,
                _ => return None,
            },
        }),
        (None, None, Some(label)) if style.is_none() => Some(BridgeCardPart::Button {
            label: label.clone(),
            link: part.link.clone().filter(|l| l.starts_with("https://"))?,
        }),
        (None, None, None) if !part.row.is_empty() && place == Place::Card => {
            Some(BridgeCardPart::Row {
                parts: parts(&part.row, Place::Row, pictures)?,
            })
        }
        (None, None, None) if !part.column.is_empty() && place == Place::Row => {
            Some(BridgeCardPart::Column {
                parts: parts(&part.column, Place::Column, pictures)?,
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn card(parts: Value) -> Vec<CardPart> {
        serde_json::from_value(parts).unwrap()
    }
    fn drawn(parts: Value) -> Value {
        serde_json::to_value(view(&card(parts))).unwrap()
    }
    fn body(text: &str) -> Value {
        json!({"kind": "text", "text": text, "style": "body"})
    }

    #[test]
    fn every_part_reaches_the_webview() {
        let picture = |n: u8| json!({"picture": format!("https://a.example/{n}"), "alt": "Pier"});
        let poster = json!({"picture": "https://a.example/2", "alt": "Pier", "as": "poster"});
        let shown = |n: u8, shape: &str| {
            json!({
                "kind": "picture", "index": n, "alt": "Pier", "shape": shape,
                "source": format!("https://a.example/{n}"),
            })
        };
        assert_eq!(
            drawn(json!([
                picture(0),
                {"text": "Harbour Lights", "as": "title"},
                {"row": [
                    {"column": [{"text": "Took", "as": "note"}, {"text": "12 min", "as": "strong"}, picture(1)]},
                    poster,
                    {"button": "Listen", "link": "https://a.example/listen"},
                ]},
                {"text": "Out now"},
                picture(3),
            ])),
            json!([
                shown(0, "wide"),
                {"kind": "text", "text": "Harbour Lights", "style": "title"},
                {"kind": "row", "parts": [
                    {"kind": "column", "parts": [
                        {"kind": "text", "text": "Took", "style": "note"},
                        {"kind": "text", "text": "12 min", "style": "strong"},
                        shown(1, "square"),
                    ]},
                    shown(2, "poster"),
                    {"kind": "button", "label": "Listen", "link": "https://a.example/listen"},
                ]},
                body("Out now"),
                shown(3, "wide"),
            ])
        );
        assert_eq!(view(&[]), []);
    }

    #[test]
    fn something_newer_shows_its_fallback_or_the_plain_text() {
        let text = json!({"text": "Film for Saturday"});
        assert_eq!(
            drawn(json!([text, {"fallback": "a or b?"}])),
            json!([body("Film for Saturday"), body("a or b?")])
        );
        for unknown in [
            json!({}),
            json!({"text": "Loud", "as": "shout"}),
            json!({"picture": "https://a.example/p", "alt": "Pier", "as": "round"}),
            json!({"picture": "https://a.example/p", "alt": "Pier", "as": "poster"}),
            json!({"picture": "https://a.example/p"}),
            json!({"button": "Open"}),
            json!({"button": "Open", "link": "http://a.example/"}),
            json!({"button": "Open", "link": "javascript:alert(1)"}),
            json!({"column": [{"text": "Outside a row"}]}),
            json!({"row": [{"row": [{"text": "Too deep"}]}]}),
        ] {
            assert_eq!(drawn(json!([text, unknown])), json!([]), "{unknown}");
            let mut kept = unknown.clone();
            kept["fallback"] = json!("Instead");
            assert_eq!(drawn(json!([kept])), json!([body("Instead")]), "{unknown}");
        }
    }

    #[test]
    fn pictures_keep_the_servers_numbers_after_a_replaced_part() {
        let replaced = json!({
            "picture": "https://a.example/0", "alt": "Pier", "as": "round", "fallback": "A pier"
        });
        let picture = json!({"picture": "https://a.example/1", "alt": "Pier"});
        assert_eq!(drawn(json!([replaced, picture]))[1]["index"], 1);
    }
}
