//! Plain text out of publisher markup.

/// The named references for U+00A0 to U+00FF, in order.
const LATIN: &str = "nbsp iexcl cent pound curren yen brvbar sect uml copy ordf laquo not shy reg macr deg plusmn sup2 sup3 acute micro para middot cedil sup1 ordm raquo frac14 frac12 frac34 iquest Agrave Aacute Acirc Atilde Auml Aring AElig Ccedil Egrave Eacute Ecirc Euml Igrave Iacute Icirc Iuml ETH Ntilde Ograve Oacute Ocirc Otilde Ouml times Oslash Ugrave Uacute Ucirc Uuml Yacute THORN szlig agrave aacute acirc atilde auml aring aelig ccedil egrave eacute ecirc euml igrave iacute icirc iuml eth ntilde ograve oacute ocirc otilde ouml divide oslash ugrave uacute ucirc uuml yacute thorn yuml";
/// What browsers show for `&#145;` to `&#151;`.
const WINDOWS: [char; 7] = ['‘', '’', '“', '”', '•', '–', '—'];
/// The longest reference worth looking for, without `&` and `;`.
const MAX_REFERENCE: usize = 10;

/// Collapses spaces, drops characters that change how the text around them is
/// shown, and keeps at most `max` characters.
pub(super) fn clip(value: Option<String>, max: usize) -> Option<String> {
    let text = value?
        .chars()
        .filter(|c| c.is_whitespace() || !unsafe_mark(*c))
        .collect::<String>();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        None
    } else {
        Some(text.chars().take(max).collect())
    }
}

/// Controls, invisible spaces and marks that reorder text. A name must not
/// turn the rest of a card around.
fn unsafe_mark(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{ad}' | '\u{61c}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{feff}'
        )
        || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}')
}

/// Replaces HTML character references once. Unknown ones stay as written.
pub(super) fn decode(value: &str) -> String {
    let mut text = String::with_capacity(value.len());
    let mut rest = value;
    while let Some((before, after)) = rest.split_once('&') {
        text.push_str(before);
        let end = after
            .bytes()
            .take(MAX_REFERENCE + 1)
            .position(|byte| byte == b';');
        if let Some(end) = end
            && let Some(found) = after.get(..end).and_then(reference)
        {
            text.push(found);
            rest = after.get(end + 1..).unwrap_or_default();
        } else {
            text.push('&');
            rest = after;
        }
    }
    text.push_str(rest);
    text
}

fn reference(name: &str) -> Option<char> {
    if let Some(number) = name.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16),
            None => number.parse(),
        }
        .ok()?;
        return match code {
            0x85 => Some('…'),
            0x91..=0x97 => WINDOWS.get(usize::try_from(code - 0x91).ok()?).copied(),
            _ => char::from_u32(code),
        };
    }
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "ndash" => '–',
        "mdash" => '—',
        "lsquo" => '‘',
        "rsquo" => '’',
        "sbquo" => '‚',
        "ldquo" => '“',
        "rdquo" => '”',
        "bdquo" => '„',
        "hellip" => '…',
        "bull" => '•',
        "euro" => '€',
        "trade" => '™',
        "OElig" => 'Œ',
        "oelig" => 'œ',
        "Scaron" => 'Š',
        "scaron" => 'š',
        "ensp" | "emsp" | "thinsp" => ' ',
        _ => {
            let at = LATIN.split(' ').position(|known| known == name)?;
            char::from_u32(0xa0 + u32::try_from(at).ok()?)?
        }
    })
}

/// The words of an HTML fragment. A tag separates words.
pub(super) fn visible(html: &str) -> String {
    let mut text = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => {
                in_tag = true;
                text.push(' ');
            }
            '>' if in_tag => in_tag = false,
            _ if !in_tag => text.push(c),
            _ => {}
        }
    }
    decode(&text)
}

/// The text of an HTML fragment where tags only add color or weight.
pub(super) fn unstyled(html: &str) -> String {
    let mut text = String::new();
    let mut rest = html;
    while let Some((before, tag)) = rest.split_once('<') {
        text.push_str(before);
        rest = tag.split_once('>').map_or("", |(_, after)| after);
    }
    text.push_str(rest);
    decode(&text)
}

/// The first lines of a file, with their indentation. Like other text it has
/// no marks that change how it is read.
pub(super) fn excerpt(lines: impl Iterator<Item = String>) -> Option<String> {
    const LINES: usize = 8;
    const WIDTH: usize = 120;
    let lines = lines
        .map(|line| {
            let line = line.replace('\t', "    ").replace('\u{a0}', " ");
            let line = line.chars().filter(|c| !unsafe_mark(*c)).take(WIDTH);
            line.collect::<String>().trim_end().to_owned()
        })
        .skip_while(String::is_empty)
        .take(LINES)
        .collect::<Vec<_>>();
    let text = lines.join("\n").trim_end().to_owned();
    (!text.is_empty()).then_some(text)
}

/// Whether two titles name the same thing. A site often adds its own name to
/// one of them.
pub(super) fn same_title(a: &str, b: &str) -> bool {
    let plain = |s: &str| {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect::<String>()
    };
    let (a, b) = (plain(a), plain(b));
    let (short, long) = if a.len() < b.len() { (a, b) } else { (b, a) };
    !short.is_empty() && (short == long || (short.len() >= 4 && long.contains(&short)))
}

#[cfg(test)]
mod tests {
    use super::{clip, decode, same_title, visible};

    #[test]
    fn references_become_the_characters_they_name() {
        for (raw, text) in [
            ("Apple&#039;s", "Apple's"),
            ("we&#x27;ve", "we've"),
            ("&quot;Hi&quot; &amp; bye", "\"Hi\" & bye"),
            ("Fl&oslash;ibanen &ndash; &Aring;s", "Fløibanen – Ås"),
            ("caf&eacute;&nbsp;&yuml;", "café\u{a0}ÿ"),
            ("it&#146;s", "it’s"),
            // One pass only, and nothing that isn't a reference.
            ("&amp;lt;b&amp;gt;", "&lt;b&gt;"),
            (
                "AT&T; R&D &unknown; &#xZZ; &#99999999; &",
                "AT&T; R&D &unknown; &#xZZ; &#99999999; &",
            ),
            ("&ø;&", "&ø;&"),
        ] {
            assert_eq!(decode(raw), text, "{raw}");
        }
    }

    #[test]
    fn hidden_marks_cannot_reorder_a_card() {
        let name = Some("\u{202e}\u{202d}bees\u{202c}\u{200b}\u{7} \n here".to_owned());
        assert_eq!(clip(name, 100).as_deref(), Some("bees here"));
        assert_eq!(clip(Some("\u{2066}\u{feff} ".into()), 100), None);
    }

    #[test]
    fn only_the_words_of_a_fragment_are_kept() {
        let text = visible("From <a href='bad'>Soulhack</a>,&nbsp;2007 > 2006");
        assert_eq!(
            clip(Some(text), 100).as_deref(),
            Some("From Soulhack , 2007 > 2006")
        );
    }

    #[test]
    fn titles_match_with_or_without_the_name_of_the_site() {
        assert!(same_title("Easy pancakes", "Easy Pancakes | Good Food"));
        assert!(same_title("Up", "UP"));
        assert!(!same_title("Up", "How to look up"));
        assert!(!same_title("Easy pancakes", "How to make perfect pancakes"));
        assert!(!same_title("", "Pancakes"));
    }
}
