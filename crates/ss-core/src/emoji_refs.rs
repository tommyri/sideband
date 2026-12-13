//! Source positions for custom emoji. Always use the final stored UTF-8 body.
//! Match Markdown text only, never code, image alt text or URL destinations.
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

use crate::emoji::normalize_name;

/// One eligible occurrence, in source order. Adjacent shortcodes form a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    /// Offset in the stored body in bytes.
    pub start: usize,
    /// Lowercase name without colons.
    pub name: String,
}

impl Token {
    /// End of the raw shortcode, exclusive.
    pub fn end(&self) -> usize {
        self.start + self.name.len() + 2
    }
}

fn attached(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | ':')
}

fn scan(text: &str, offset: usize, out: &mut Vec<Token>) {
    let bytes = text.as_bytes();
    let mut pos = 0;
    while let Some(relative) = text[pos..].find(':') {
        let begin = pos + relative;
        pos = begin;
        let before = out.len();
        while bytes.get(pos) == Some(&b':') {
            let mut end = pos + 1;
            while bytes
                .get(end)
                .is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'+' | b'-'))
            {
                end += 1;
            }
            if end == pos + 1 || bytes.get(end) != Some(&b':') {
                break;
            }
            if let Ok(name) = normalize_name(&text[pos + 1..end]) {
                out.push(Token {
                    start: offset + pos,
                    name,
                });
            }
            pos = end + 1;
        }
        if text[..begin].chars().next_back().is_some_and(attached)
            || text[pos..].chars().next().is_some_and(attached)
        {
            out.truncate(before);
        }
        pos = pos.max(begin + 1);
    }
}

/// Candidate custom emoji. Callers decide whether a particular name existed.
#[must_use]
pub fn tokens(body: &str) -> Vec<Token> {
    let mut out = Vec::new();
    if !body.contains(':') {
        return out;
    }
    let mut skip = 0_u32;
    let mut pending: Option<std::ops::Range<usize>> = None;
    let parser = Parser::new_ext(body, Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH);
    for (event, range) in parser.into_offset_iter() {
        let text = skip == 0 && matches!(event, Event::Text(_));
        if let Some(run) = &mut pending
            && text
            && range.start == run.end
        {
            run.end = range.end;
            continue;
        }
        if let Some(run) = pending.take() {
            scan(&body[run.clone()], run.start, &mut out);
        }
        match event {
            Event::Start(Tag::CodeBlock(_) | Tag::Image { .. } | Tag::Link { .. }) => skip += 1,
            Event::End(TagEnd::CodeBlock | TagEnd::Image | TagEnd::Link) => {
                skip = skip.saturating_sub(1);
            }
            _ if text => pending = Some(range),
            _ => {}
        }
    }
    if let Some(run) = pending {
        scan(&body[run.clone()], run.start, &mut out);
    }
    // The Markdown parser may omit an escaping backslash from a text
    // event's source span. An escaped opening colon must remain literal.
    out.retain(|token| {
        body.as_bytes()[..token.start]
            .iter()
            .rev()
            .take_while(|b| **b == b'\\')
            .count()
            .is_multiple_of(2)
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_fixture_positions_agree_with_markdown_source_spans() {
        #[derive(serde::Deserialize)]
        struct Example {
            body: String,
            starts: Vec<usize>,
        }
        let examples: Vec<Example> =
            serde_json::from_str(include_str!("../data/emoji-references.json")).unwrap();
        for Example { body, starts } in examples {
            let actual: Vec<_> = tokens(&body)
                .iter()
                .filter(|t| t.name == "tapeloop")
                .map(|t| body[..t.start].encode_utf16().count())
                .collect();
            assert_eq!(actual, starts, "{body}");
        }
    }

    #[test]
    fn source_offsets_are_utf8_and_skip_markdown_syntax() {
        let body = "🎉 :Party::a_bc: and **:parrot:** ` :ignore: `\n\n~~~\n:ignore:\n~~~\n\n[:ignore:](https://a/:ignore:) a:no: :no:é ![alt :ignore:](pic)";
        let refs = tokens(body);
        assert_eq!(
            refs.iter()
                .map(|r| &body[r.start..r.end()])
                .collect::<Vec<_>>(),
            [":Party:", ":a_bc:", ":parrot:"]
        );
        assert_eq!(refs[0].start, 5);
        assert_eq!(refs[0].name, "party");
    }
}
